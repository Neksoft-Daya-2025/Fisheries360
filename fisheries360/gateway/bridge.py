"""Optional MQTT/JSONL edge adapter. ERP, validation and business rules remain Rust."""
import argparse
import datetime
import hashlib
import json
import os
import sqlite3
import ssl
import sys
import threading
import time
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlparse
from urllib.request import Request, HTTPRedirectHandler, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs): return None


send_request = build_opener(NoRedirect()).open


def validate(payload):
    if not isinstance(payload, dict): raise ValueError('A JSON object is required.')
    if not isinstance(payload.get('eventId'), str) or not 1 <= len(payload['eventId'].encode()) <= 120:
        raise ValueError('A stable eventId of 1-120 bytes is required.')
    stamp = payload.get('measuredAt', '')
    try:
        date = datetime.datetime.fromisoformat(stamp.replace('Z', '+00:00'))
        if date.tzinfo is None: raise ValueError()
    except (ValueError, AttributeError): raise ValueError('A timezone-aware measuredAt timestamp is required.') from None
    encoded = json.dumps(payload, sort_keys=True, separators=(',', ':'), allow_nan=False)
    if len(encoded.encode()) > 16000: raise ValueError('Payload exceeds the gateway size limit.')
    return encoded


class Outbox:
    def __init__(self, path):
        self.path = Path(path)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        with self.connect() as c:
            c.execute('CREATE TABLE IF NOT EXISTS outbox(id TEXT PRIMARY KEY,payload TEXT NOT NULL,state TEXT NOT NULL DEFAULT \'pending\',error TEXT NOT NULL DEFAULT \'\')')

    def connect(self): return sqlite3.connect(self.path, timeout=5)

    def enqueue(self, payload, limit=10000):
        encoded = validate(payload)
        key = hashlib.sha256(encoded.encode()).hexdigest()
        with self.connect() as c:
            c.execute('BEGIN IMMEDIATE')
            if c.execute('SELECT 1 FROM outbox WHERE id=?', (key,)).fetchone(): return
            if c.execute('SELECT COUNT(*) FROM outbox').fetchone()[0] >= limit:
                raise ValueError('Outbox is full. Drain or inspect quarantined records before restarting.')
            c.execute('INSERT INTO outbox(id,payload)VALUES(?,?)', (key, encoded))

    def pending(self):
        with self.connect() as c: return c.execute("SELECT id,payload FROM outbox WHERE state='pending' ORDER BY rowid LIMIT 100").fetchall()

    def count(self):
        with self.connect() as c: return c.execute('SELECT COUNT(*) FROM outbox').fetchone()[0]

    def done(self, key):
        with self.connect() as c: c.execute('DELETE FROM outbox WHERE id=?', (key,))

    def quarantine(self, key, status):
        with self.connect() as c: c.execute("UPDATE outbox SET state='quarantined',error=? WHERE id=?", (str(status), key))


def deliver(box, key, encoded, endpoint, token, send=send_request):
    request = Request(endpoint, data=encoded.encode(), headers={'Content-Type':'application/json','Authorization':'Bearer '+token}, method='POST')
    try:
        with send(request, timeout=10) as response:
            result = json.loads(response.read(65536))
            if result.get('accepted') is not True: return False
        box.done(key)
        return True
    except HTTPError as error:
        if 400 <= error.code < 500 and error.code not in (408, 429):
            box.quarantine(key, error.code)
            print('Gateway record quarantined (HTTP '+str(error.code)+'). Inspect the outbox; credentials are not logged.', file=sys.stderr)
        return False
    except (URLError, TimeoutError, OSError, ValueError): return False


def drain(box, endpoint, token):
    for key, encoded in box.pending():
        if not deliver(box, key, encoded, endpoint, token): break


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--endpoint', default='http://127.0.0.1:3600/api/telemetry')
    parser.add_argument('--outbox', default='data/gateway-outbox.db')
    parser.add_argument('--flush', action='store_true', help='Retry pending rows once and exit.')
    parser.add_argument('--retry-quarantined', action='store_true', help='Explicitly retry quarantined data after fixing its cause.')
    parser.add_argument('--mqtt-host')
    parser.add_argument('--mqtt-port', type=int, default=8883)
    parser.add_argument('--topic', default='fisheries/telemetry')
    parser.add_argument('--client-id', default='fisheries360-edge')
    parser.add_argument('--local-mqtt', action='store_true', help='Allow plaintext MQTT only on loopback.')
    args = parser.parse_args()
    token = os.environ.get('FISHERIES_DEVICE_TOKEN')
    if not token: parser.error('Set FISHERIES_DEVICE_TOKEN to the registered device token.')
    target = urlparse(args.endpoint)
    if target.scheme != 'https' and not (target.scheme == 'http' and target.hostname in ('127.0.0.1','localhost','::1')):
        parser.error('Use HTTPS or loopback HTTP for the ERP endpoint.')
    box = Outbox(args.outbox)
    if args.retry_quarantined:
        with box.connect() as c: c.execute("UPDATE outbox SET state='pending',error='' WHERE state='quarantined'")
    if args.flush:
        drain(box,args.endpoint,token)
        return 2 if box.count() else 0
    if not args.mqtt_host:
        for line in sys.stdin:
            if line.strip(): box.enqueue(json.loads(line)); drain(box,args.endpoint,token)
        return 2 if box.count() else 0
    try: import paho.mqtt.client as mqtt
    except ImportError: parser.error('Install the optional MQTT adapter: pip install -r gateway/requirements.txt')
    if args.local_mqtt and args.mqtt_host not in ('127.0.0.1','localhost','::1'):
        parser.error('Plaintext MQTT is restricted to loopback.')
    client = mqtt.Client(mqtt.CallbackAPIVersion.VERSION2, client_id=args.client_id, clean_session=False, manual_ack=True)
    if not args.local_mqtt: client.tls_set(cert_reqs=ssl.CERT_REQUIRED)
    if os.environ.get('MQTT_USERNAME'): client.username_pw_set(os.environ['MQTT_USERNAME'], os.environ.get('MQTT_PASSWORD'))
    failed = threading.Event()
    def connected(client, userdata, flags, reason, properties):
        if not reason.is_failure: client.subscribe(args.topic, qos=1)
    def received(client, userdata, message):
        try:
            if len(message.payload)>16000: raise ValueError()
            box.enqueue(json.loads(message.payload))
            if message.qos: client.ack(message.mid,message.qos)
        except (ValueError, OSError, sqlite3.Error):
            print('MQTT input could not be stored. It was not acknowledged. Correct the source or outbox before restarting.', file=sys.stderr)
            failed.set()
    client.on_connect,client.on_message = connected,received
    client.reconnect_delay_set(min_delay=1,max_delay=60)
    client.connect_async(args.mqtt_host,args.mqtt_port,keepalive=60)
    client.loop_start()
    try:
        while not failed.is_set():
            drain(box,args.endpoint,token)
            failed.wait(2)
    except KeyboardInterrupt: pass
    finally: client.disconnect(); client.loop_stop()
    return 2 if failed.is_set() or box.count() else 0


if __name__=='__main__':
    try: sys.exit(main())
    except (ValueError, json.JSONDecodeError):
        print('Invalid input; no credentials or payloads were logged.',file=sys.stderr)
        sys.exit(2)

"""Actual Paho client against local MQTT and HTTP protocol fixtures, without hardware."""
import importlib.util
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from bridge import Outbox


def packet(sock):
    first=sock.recv(1)
    if not first: raise EOFError()
    length,multiplier=0,1
    for _ in range(4):
        value=sock.recv(1)[0];length+=(value&127)*multiplier
        if not value&128: break
        multiplier*=128
    body=b''
    while len(body)<length:
        chunk=sock.recv(length-len(body))
        if not chunk: raise EOFError()
        body+=chunk
    return first[0],body


def encode_length(length):
    result=b''
    while True:
        digit=length%128;length//=128
        result+=bytes([digit|128 if length else digit])
        if not length: return result


try: HAS_MQTT=importlib.util.find_spec('paho.mqtt.client') is not None
except ModuleNotFoundError: HAS_MQTT=False


@unittest.skipUnless(HAS_MQTT,'Optional paho-mqtt adapter is not installed in this interpreter.')
class MQTTTests(unittest.TestCase):
    def test_qos_one_message_is_persisted_acknowledged_and_forwarded(self):
        received,acked=threading.Event(),threading.Event()
        payload={'eventId':'mqtt-fixture-1','measuredAt':'2026-12-12T01:00:00Z','values':{'water':{'temp_f':77}}}
        requests=[]
        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                requests.append((self.headers.get('Authorization'),json.loads(self.rfile.read(int(self.headers['Content-Length'])))))
                body=b'{"accepted":true}'
                self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body);received.set()
            def log_message(self,*args): pass
        http=HTTPServer(('127.0.0.1',0),Handler)
        listener=socket.socket();listener.bind(('127.0.0.1',0));listener.listen();listener.settimeout(8)
        def broker():
            try:
                with listener.accept()[0] as connection:
                    connection.settimeout(8)
                    kind,_=packet(connection);assert kind>>4==1
                    connection.sendall(b'\x20\x02\x00\x00')
                    kind,body=packet(connection);assert kind>>4==8
                    connection.sendall(b'\x90\x03'+body[:2]+b'\x01')
                    topic=b'fisheries/telemetry'
                    body=len(topic).to_bytes(2,'big')+topic+b'\x00\x01'+json.dumps(payload).encode()
                    connection.sendall(b'\x32'+encode_length(len(body))+body)
                    kind,body=packet(connection)
                    if kind==0x40 and body==b'\x00\x01': acked.set()
                    received.wait(8)
            except (OSError,EOFError,AssertionError): pass
        threading.Thread(target=http.serve_forever,daemon=True).start()
        threading.Thread(target=broker,daemon=True).start()
        process=None
        try:
            with tempfile.TemporaryDirectory() as folder:
                queue=Path(folder)/'outbox.db'
                env={**os.environ,'FISHERIES_DEVICE_TOKEN':'fixture-only-token'}
                process=subprocess.Popen([sys.executable,str(Path(__file__).with_name('bridge.py')),'--mqtt-host','127.0.0.1','--mqtt-port',str(listener.getsockname()[1]),'--local-mqtt','--endpoint',f'http://127.0.0.1:{http.server_port}/api/telemetry','--outbox',str(queue)],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
                self.assertTrue(received.wait(8),'MQTT data did not reach the HTTP fixture')
                self.assertTrue(acked.wait(2),'Persisted QoS 1 message was not acknowledged')
                deadline=time.monotonic()+3
                while time.monotonic()<deadline and Outbox(queue).count(): time.sleep(.05)
                self.assertEqual(Outbox(queue).count(),0)
                self.assertEqual(requests,[('Bearer fixture-only-token',payload)])
                process.terminate();process.communicate(timeout=5);process=None
        finally:
            if process:
                process.terminate();process.communicate(timeout=5)
            http.shutdown();http.server_close();listener.close()

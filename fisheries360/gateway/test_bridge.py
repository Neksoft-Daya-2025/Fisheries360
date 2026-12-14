import json
import tempfile
import unittest
from pathlib import Path
from urllib.error import HTTPError, URLError
from bridge import Outbox, validate, deliver


class Reply:
    def __enter__(self): return self
    def __exit__(self, *args): pass
    def read(self, limit): return b'{"accepted":true}'


class BridgeTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.box = Outbox(Path(self.temp.name) / 'queue.db')
        self.payload = {'eventId':'sample-1','measuredAt':'2026-12-12T01:00:00Z','values':{'temp':77}}

    def tearDown(self): self.temp.cleanup()

    def test_queue_survives_restart_and_deduplicates(self):
        self.box.enqueue(self.payload); self.box.enqueue(self.payload)
        box = Outbox(self.box.path)
        self.assertEqual(box.count(),1)
        key, data = box.pending()[0]
        self.assertEqual(json.loads(data),self.payload)
        seen=[]
        def send(request, **kwargs):
            seen.append(json.loads(request.data)); return Reply()
        self.assertTrue(deliver(box,key,data,'http://127.0.0.1:3600/api/telemetry','test-only',send))
        self.assertEqual(seen,[self.payload]); self.assertEqual(box.count(),0)

    def test_transient_kept_permanent_quarantined(self):
        self.box.enqueue(self.payload); key,data=self.box.pending()[0]
        def offline(*args,**kwargs): raise URLError('offline')
        self.assertFalse(deliver(self.box,key,data,'http://127.0.0.1:3600/api/telemetry','test-only',offline))
        self.assertEqual(self.box.count(),1)
        def reject(*args,**kwargs): raise HTTPError('url',400,'bad data',{},None)
        self.assertFalse(deliver(self.box,key,data,'http://127.0.0.1:3600/api/telemetry','test-only',reject))
        self.assertEqual(self.box.pending(),[]); self.assertEqual(self.box.count(),1)

    def test_invalid_and_full_queue_are_rejected(self):
        with self.assertRaises(ValueError): validate({'temperature':25})
        with self.assertRaises(ValueError): validate({'eventId':'x','measuredAt':'y'})
        self.box.enqueue(self.payload)
        with self.assertRaises(ValueError): self.box.enqueue({**self.payload,'eventId':'other'},limit=1)

    def test_replays_remain_distinct_from_changed_payload(self):
        self.box.enqueue(self.payload)
        self.box.enqueue({**self.payload,'values':{'temp':79}})
        self.assertEqual(self.box.count(),2)  # Rust API rejects reused eventId with changed data.


if __name__=='__main__': unittest.main()

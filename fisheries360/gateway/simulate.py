"""Generate labelled canonical water data; no equipment is operated."""
import argparse
import datetime
import json
import math
import time
import uuid

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--samples',type=int,default=12)
parser.add_argument('--interval',type=float,default=1)
parser.add_argument('--scenario',choices=['normal','low-oxygen','turbid'],default='normal')
args=parser.parse_args()
if not 1<=args.samples<=10000 or not 0<=args.interval<=3600: parser.error('Invalid sample count or interval.')
for i in range(args.samples):
    print(json.dumps({'eventId':'sim-'+str(uuid.uuid4()),'measuredAt':datetime.datetime.now(datetime.timezone.utc).isoformat(),'simulated':True,'temperature':round(26+math.sin(i/3),2),'oxygen':round((2.5 if args.scenario=='low-oxygen' else 6)+math.sin(i/4)*0.2,2),'ph':7.4,'turbidity':95 if args.scenario=='turbid' else 18,'note':'SIMULATED gateway data; no physical sensor or equipment action'}),flush=True)
    if i+1<args.samples: time.sleep(args.interval)

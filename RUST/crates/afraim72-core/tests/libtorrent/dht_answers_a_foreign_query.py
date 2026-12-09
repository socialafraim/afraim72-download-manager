"""A real DHT client asks our serving node, and says so itself.

libtorrent only puts a node in its routing table after that node answered one of its
queries with a valid reply, so `dht_nodes > 0` here is libtorrent's own statement that our
node answered it. Nothing in this script inspects our engine.

usage: dht_answers_a_foreign_query.py <our-dht-port> <log-path>
"""
import sys
import time
import warnings

import libtorrent as lt

# the 2.x binding deprecates status()/dht_state() in favour of a status object we do not
# need here; the fields read below are the same ones, and a warning is not evidence
warnings.filterwarnings("ignore", category=DeprecationWarning)

port = int(sys.argv[1])
log_path = sys.argv[2]
log = open(log_path, "w", encoding="utf-8")


def say(line):
    log.write(line + "\n")
    log.flush()
    print(line, flush=True)


ses = lt.session({
    "listen_interfaces": "127.0.0.1:0",
    "enable_dht": True,
    "enable_lsd": False,
    "enable_upnp": False,
    "enable_natpmp": False,
    "alert_mask": 0xFFFFFFFF,
    # our node is the only candidate: no router, no outside traffic
    "dht_bootstrap_nodes": "",
})
ses.add_dht_node(("127.0.0.1", port))
say("ASKING 127.0.0.1:%d" % port)

best = 0
deadline = time.time() + 20
while time.time() < deadline:
    time.sleep(0.25)
    best = max(best, ses.status().dht_nodes)
    if best > 0:
        break
say("DHT_NODES %d" % best)

try:
    nodes = [str(n) for n in ses.dht_state().nodes]
except Exception as error:  # the field moved between bindings; never hide it
    nodes = ["unavailable: %s" % error]
say("DHT_STATE_NODES " + " ".join(nodes))

# libtorrent's own dump of every DHT packet it sends and receives: a line starting
# "<== [127.0.0.1:PORT]" is libtorrent quoting the reply our node sent it, verbatim.
for alert in ses.pop_alerts():
    name = type(alert).__name__
    if name == "dht_pkt_alert":
        say("PKT " + str(alert).replace("\n", " "))
    elif "dht" in name:
        say("ALERT %s: %s" % (name, str(alert)[:160]))
say("DONE")

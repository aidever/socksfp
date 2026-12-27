"""Exercise a real server between two disposable Linux network namespaces."""
import base64
import contextlib
import concurrent.futures
import hashlib
import hmac
import http.server
import json
import os
from pathlib import Path
import socket
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parents[1]
BIN = os.environ.get('SOCKSFP_BIN', str(HERE / 'target/debug/socksfp'))
ADDR = '11.22.33.254'  # Only exists in our isolated, route-less link.
IFACE = 'sfp0'
PORT = 18988


def ip(*args):
    subprocess.run(['ip', *args], check=True)


def peer():
    print('started', flush=True)
    sys.stdin.readline()
    ip('addr', 'add', ADDR + '/24', 'dev', 'sfp1')
    ip('link', 'set', 'sfp1', 'up')
    capture = socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.htons(3))
    capture.bind(('sfp1', 0))

    def monitor():
        while True:
            frame = capture.recv(4096)
            if frame[12:14] == b'\x08\x00' and frame[23] == 6 and frame[47] == 2:
                opts = frame[54:34 + (frame[46] >> 4) * 4]
                order = []
                scale = None
                while opts:
                    tag = opts[0]
                    order.append(tag)
                    if tag == 3 and len(opts) >= 3:
                        scale = opts[2]
                    if not tag:
                        break
                    opts = opts[1 if tag == 1 else opts[1]:]
                print(json.dumps([socket.inet_ntoa(frame[26:30]), frame[22], order, int.from_bytes(frame[48:50], 'big'), scale]), flush=True)

    def udp():
        s = socket.socket(type=socket.SOCK_DGRAM)
        s.bind((ADDR, PORT))
        while True:
            data, addr = s.recvfrom(65535)
            s.sendto(data, addr)

    def copy(stream):
        # Quota exhaustion and operator disconnects can reset the peer.
        with stream, contextlib.suppress(ConnectionResetError, BrokenPipeError):
            while data := stream.recv(4096):
                stream.sendall(data)
    threading.Thread(target=monitor, daemon=True).start()
    threading.Thread(target=udp, daemon=True).start()
    listener = socket.socket()
    listener.bind((ADDR, PORT))
    listener.listen()
    print('ready', flush=True)
    while True:
        threading.Thread(target=copy, args=(listener.accept()[0],), daemon=True).start()


def request(route, data=None, *, code=200, key=None, method=None):
    headers = {'Authorization': 'Bearer ' + (root / 'admin.token').read_text().strip(),
               'Content-Type': 'application/json'}
    if key:
        headers['Idempotency-Key'] = key
    url = 'http://127.0.0.1:19080/api/v1/' + route
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(url, body, headers, method=method)
    try:
        res = urllib.request.build_opener(urllib.request.ProxyHandler({})).open(req, timeout=4)
    except urllib.error.HTTPError as err:
        res = err
    with res:
        reply = json.load(res)
        assert res.status == code, (route, res.status, reply.get('error'))
        return reply


def start():
    binary, user = BIN, {}
    if os.environ.get("TEST_UNPRIVILEGED"):
        # Drop privileges for the proxy only. The parent owns the test network.
        binary = str(root / 'socksfp')
        if not Path(binary).exists():
            shutil.copyfile(BIN, binary)
            os.chmod(binary, 0o755)
            os.chown(root, 65534, 65534)
        user = dict(user=65534,group=65534,extra_groups=[])
    child = subprocess.Popen([binary, '--config', str(root / 'node.toml'), '--data', str(root), 'serve'], **user)
    for _ in range(120):
        if child.poll() is not None:
            raise RuntimeError('node stopped')
        try:
            request('system/health')
            return child
        except (FileNotFoundError, urllib.error.URLError):
            time.sleep(.05)
    child.kill()
    child.wait()
    raise TimeoutError('node not ready')


def stop(node):
    node.terminate()
    assert node.wait(5) == 0


def exact(s, n):
    data = bytearray()
    while len(data) < n:
        chunk = s.recv(n-len(data))
        assert chunk, (len(data),n)
        data.extend(chunk)
    return bytes(data)


def connect(account, cmd=1, dst=ADDR, auth=True, success=True):
    s = socket.create_connection(('127.0.0.1', 11080), timeout=4)
    s.sendall(bytes([5, 1, 2]))
    assert exact(s, 2) == bytes([5, 2])
    creds = bytearray([1])
    for k in ('username', 'password'):
        value = account[k].encode()
        creds.extend(bytes([len(value)]) + value)
    s.sendall(creds)
    assert exact(s, 2) == bytes([1, 0 if auth else 1])
    if not auth:
        s.close()
        return
    s.sendall(bytes([5, cmd, 0, 1]) + socket.inet_aton(dst) + struct.pack('!H', PORT if cmd == 1 else 0))
    rsp = exact(s, 10)
    assert (rsp[1] == 0) == success, rsp
    if not success:
        s.close()
        return
    return s, (socket.inet_ntoa(rsp[4:8]), int.from_bytes(rsp[8:], 'big'))


deliveries = []


class Hook(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        data = self.rfile.read(int(self.headers['Content-Length']))
        signature = self.headers['X-Socksfp-Signature']
        ts = self.headers['X-Socksfp-Timestamp']
        key = (root / 'webhook.key').read_bytes().strip()
        sig = hmac.digest(key, ts.encode() + b'.' + data, hashlib.sha256)
        assert hmac.compare_digest(base64.urlsafe_b64encode(sig).decode().rstrip('='), signature)
        assert b'password' not in data
        deliveries.append(json.loads(data)['id'])
        self.send_response(503 if len(deliveries) == 1 else 204)
        self.end_headers()


def test(p, profile):
    (root / 'node.toml').write_text(f"""
admin = "127.0.0.1:19080"
listen = ["127.0.0.1:11080"]
webhook = "http://127.0.0.1:19081/events"
profiles = "{profile}"
[interfaces]
sfp0 = 14
""")
    callback = http.server.HTTPServer(('127.0.0.1', 19081), Hook)
    threading.Thread(target=callback.serve_forever, daemon=True).start()
    node = start()
    try:
        for i in [1, 2]:
            request('egresses', dict(name=f'local-{i}', local_ip=f'11.22.33.{i}', interface=IFACE))
        data = dict(user=dict(name='Test', external_id='test'), egress_id=1,
                    external_id='order', quota_bytes=1000, max_connections=2, allow_udp=True)
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            results = list(pool.map(lambda _: request('subscriptions', data, key='test-order'), range(6)))
        assert sum(not r['replayed'] for r in results) == 1
        accounts = results[0]['accounts']
        assert len(accounts) == 4
        connect({**accounts[0], 'password': 'incorrect'}, auth=False)
        connect(accounts[0], dst='127.0.0.1', success=False)
        for acc in accounts:
            sock, bind = connect(acc)
            with sock:
                sock.sendall(b'ping')
                assert exact(sock, 4) == b'ping'
            src, ttl, opts, window, scale = json.loads(p.stdout.readline())
            assert bind[0] == src == '11.22.33.1'
            if profile != 'off':
                assert ttl == (128 if acc['profile'] == 'windows' else 64)
            if profile == 'ebpf':
                assert opts == {'windows':[2,1,3,1,1,4], 'apple':[2,1,1,8,4,1,3,0],
                    'android':[2,4,8,1,3], 'linux':[2,4,8,1,3]}[acc['profile']], opts
            print(json.dumps(dict(profile=acc['profile'], source=src, ttl=ttl, window=window, wscale=scale, options=opts)))
        control, address = connect(accounts[0], 3)
        with control, socket.socket(type=socket.SOCK_DGRAM) as udp:
            udp.settimeout(3)
            data = bytes([0,0,0,1]) + socket.inet_aton(ADDR) + struct.pack('!H', PORT) + b'pong'
            udp.sendto(data, address)
            assert udp.recv(1024) == data
        assert request('subscriptions/1')['used_bytes'] == 40
        if profile == 'ebpf':
            stats = request('system/health')['hooks'][IFACE]
            print('eBPF', stats)
            assert stats['marked'] >= 4 and stats['rewritten'] >= 2
        first = connect(accounts[1])[0]
        second = connect(accounts[2])[0]
        connect(accounts[3], success=False)
        request('subscriptions/1/transfer', {'egress_id':2})
        with first, second:
            assert first.recv(1) == second.recv(1) == b''
        sock, bind = connect(accounts[0])
        assert bind[0] == '11.22.33.2'
        with sock:
            sock.sendall(b'echo')
            assert exact(sock, 4) == b'echo'
        assert request('egresses/1')['used_bytes'] == 40
        assert request('egresses/2')['used_bytes'] == 8
        for _ in range(100):
            if deliveries and deliveries.count(deliveries[0]) > 1:
                break
            time.sleep(.1)
        assert deliveries and deliveries.count(deliveries[0]) == 2
        print('Webhook signature and retry OK')
        stop(node)
        node = start()
        assert request('subscriptions/1')['used_bytes'] == 48
        sock, bind = connect(accounts[3])
        with sock:
            sock.sendall(b'x'*1000)
            assert sock.recv(1024) == b''
        assert request('subscriptions/1')['used_bytes'] == 1000
        connect(accounts[0], success=False)
        request('subscriptions/1/topup', dict(bytes=5000), key='flow')
        sock, _ = connect(accounts[0])
        request('accounts/1/rotate', {})
        with sock:
            assert sock.recv(1) == b''
        connect(accounts[0], auth=False)
        request('subscriptions/1', dict(quota_bytes=3_000_000,up_mbps=1), method='PATCH')
        sock, _ = connect(accounts[1])
        started = time.monotonic()
        with sock:
            buf = b'a' * 100_000
            sock.sendall(buf)
            assert exact(sock,len(buf)) == buf
        elapsed = time.monotonic() - started
        assert .70 <= elapsed < 4, elapsed
        print(f'Upload limit, 100000 bytes at 1 Mbps in {elapsed:.3f}s')
        ip('link','set', IFACE,'down')
        assert request('egresses/2')['state']=='offline'
        connect(accounts[2], success=False)
        ip('link','set', IFACE,'up')
        for attempt in range(50):
            state=request('egresses/2')['state']
            if state=='full':
                break
            time.sleep(.1)
        if state!='full':
            ip('-br','addr')
            raise AssertionError(state)
        sock, bind=connect(accounts[1])
        with sock:
            assert bind[0]=='11.22.33.2'
            sock.sendall(b'again')
            assert exact(sock,5)==b'again'
        print('Egress down blocked, restored with original IP')
        request('subscriptions/1/release', {})
        assert request('egresses/2')['occupied'] == 0
        print('TCP + UDP, quota, transfer, restart, credentials and release OK')
    finally:
        if node.poll() is None:
            stop(node)
        callback.shutdown()


if __name__ == '__main__':
    if len(sys.argv) == 2 and sys.argv[1] == '--peer':
        peer()
    elif len(sys.argv) != 3 or sys.argv[1] != '--isolated':
        mode = sys.argv[1] if len(sys.argv) > 1 else 'socket'
        subprocess.run(['unshare', '-n', sys.executable, __file__, '--isolated', mode], check=True, timeout=50)
    else:
        assert socket.if_nameindex() == [(1, 'lo')]
        ip('link', 'set', 'lo', 'up')
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            p = subprocess.Popen(['unshare','-n',sys.executable,__file__,'--peer'], text=True,
                                 stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            try:
                assert p.stdout.readline().strip() == 'started'
                ip('link', 'add', IFACE, 'type', 'veth', 'peer', 'name', 'sfp1', 'netns', str(p.pid))
                for i in [1, 2]:
                    ip('addr', 'add', f'11.22.33.{i}/24', 'dev', IFACE)
                ip('link', 'set', IFACE, 'up')
                p.stdin.write('\n')
                p.stdin.flush()
                assert p.stdout.readline().strip() == 'ready'
                test(p, sys.argv[2])
            finally:
                p.terminate()
                p.wait()

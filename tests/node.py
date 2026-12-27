"""Production lifecycle without external connections, root or host modifications."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

BIN = os.environ.get('SOCKSFP_BIN','target/debug/socksfp')
http = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        return s.getsockname()[1]


def api(path,token='',body=None,code=200):
    req=urllib.request.Request(f'http://127.0.0.1:{admin}/api/v1/'+path,
        None if body is None else json.dumps(body).encode(),
        {'Authorization':'Bearer '+token,'Content-Type':'application/json'})
    try:
        res=http.open(req,timeout=5)
    except urllib.error.HTTPError as exc:
        res=exc
    with res:
        assert res.status==code,(path,res.status)
        return json.load(res)


def command(*args, check=True):
    return subprocess.run([BIN,'--config',conf,'--data',root,*args],capture_output=True,
                          check=check,text=True,timeout=6)


def start():
    process=subprocess.Popen([BIN,'--config',conf,'--data',root,'serve'])
    for _ in range(100):
        try:
            api('snapshot',code=401)
            return process
        except urllib.error.URLError:
            assert process.poll() is None
            time.sleep(.05)
    process.kill()
    process.wait()
    raise AssertionError('No response')


def stop(p):
    p.terminate()
    assert p.wait(5)==0


if __name__=='__main__':
    with tempfile.TemporaryDirectory() as path:
        folder=Path(path)
        root=folder/'node'
        admin=port()
        socks=port()
        while socks==admin:
            socks=port()
        conf=folder/'config.toml'
        conf.write_text(f'admin="127.0.0.1:{admin}"\nlisten=["127.0.0.1:{socks}"]\n')
        process=start()
        try:
            token=command('token').stdout.strip()
            assert token and (root/'admin.token').stat().st_mode & 0o077==0
            assert command('serve',check=False).returncode!=0
            api('snapshot','demo',code=401)
            fresh=api('snapshot',token)
            assert not fresh['users'] and not fresh['health']['demo']
            assert json.loads(command('ctl','GET','system/health').stdout)['meter_ok']
            user=api('users',token,{'name':'初始用户','external_id':'before-backup'})
            key=api('keys',token,{'name':'只读','scope':'read'})['result']['token']
            api('users',key,{'name':'禁止'},code=403)
            api('keys',key,code=403)
            api('subscriptions/1/credentials',key,code=403)
            assert 'keys' not in api('snapshot',key)
            assert api('users?external_id=before-backup',key)[0]['id']==user['id']
            if fresh['health']['addresses']:
                iface,source=fresh['health']['addresses'][0]
                api('egresses',token,{'name':'演练资源','local_ip':source,'interface':iface,'pool':'亚太','capacity':5})
                op=api('keys',token,{'name':'商家','scope':'operator'})['result']['token']
                content=Path('docs/merchant.md').read_text()
                sample=json.loads(content.split("--data '")[1].split("'")[0])
                order=api('subscriptions',op,sample)
                assert len(order['accounts'])==4
                assert not any('password' in a for a in api('accounts',key))
                batch=json.loads(content.split('```json')[1].split('```')[0])
                assert api('import/preview',token,batch)['orders'][0]['carry_bytes']==27000000000
                api('import',token,batch)
                assert len(api('subscriptions',key))==2
                print('Merchant examples OK')
            backup=folder/'backup.db'
            command('backup',backup)
            assert command('backup',backup,check=False).returncode!=0
            api('users',token,{'name':'after-backup','external_id':'after'})
        finally:
            stop(process)
        old=root
        root=folder/'restored'
        root.mkdir(mode=0o700)
        for name in ['admin.token','vault.key','webhook.key']:
            shutil.copy2(old/name,root/name)
        shutil.copy2(backup,root/'socksfp.db')
        process=start()
        try:
            assert not api('users?external_id=after',token)
            assert api('users?external_id=before-backup',key)[0]['id']==user['id']
            if fresh['health']['addresses']:
                assert api('subscriptions/1/credentials',op)['accounts']==order['accounts']
        finally:
            stop(process)
        print('Authentication, CLI, exclusive data directory, online backup and restore OK')

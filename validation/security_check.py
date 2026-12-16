"""AppContainer token/access checks and real failed-restart fallback test."""
import argparse,ctypes,http.server,json,shutil,socket,subprocess,threading,time,urllib.request
from ctypes import wintypes
from pathlib import Path
import psutil
from site_check import CDP,wait,ROOT
from run import token_details

def access_as(pid,paths):
    k=ctypes.WinDLL('kernel32',use_last_error=True);a=ctypes.WinDLL('advapi32',use_last_error=True)
    k.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD];k.OpenProcess.restype=wintypes.HANDLE
    k.CloseHandle.argtypes=[wintypes.HANDLE]
    a.OpenProcessToken.argtypes=[wintypes.HANDLE,wintypes.DWORD,ctypes.POINTER(wintypes.HANDLE)]
    a.ImpersonateLoggedOnUser.argtypes=[wintypes.HANDLE];a.RevertToSelf.argtypes=[]
    k.CreateFileW.argtypes=[wintypes.LPCWSTR,wintypes.DWORD,wintypes.DWORD,ctypes.c_void_p,wintypes.DWORD,wintypes.DWORD,wintypes.HANDLE];k.CreateFileW.restype=wintypes.HANDLE
    process=k.OpenProcess(0x1000,False,pid);token=wintypes.HANDLE();result={}
    try:
        assert process and a.OpenProcessToken(process,0x0e,ctypes.byref(token)),ctypes.get_last_error()
        assert a.ImpersonateLoggedOnUser(token),ctypes.get_last_error()
        try:
            for name,path in paths.items():
                handle=k.CreateFileW(str(path),0x80000000,7,None,3,0,None)
                allowed=handle not in (None,ctypes.c_void_p(-1).value)
                result[name]={'read_allowed':allowed,'error':0 if allowed else ctypes.get_last_error()}
                if allowed:k.CloseHandle(handle)
        finally:assert a.RevertToSelf(),ctypes.get_last_error()
    finally:
        if token:k.CloseHandle(token)
        if process:k.CloseHandle(process)
    return result

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_GET(self):
        b=b'<!doctype html><title>Security fixture</title><p>Local security test</p>'
        self.send_response(200);self.send_header('Content-Length',str(len(b)));self.end_headers();self.wfile.write(b)

def main():
    p=argparse.ArgumentParser();p.add_argument('--app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);args=p.parse_args()
    app=args.app.resolve();out=args.output.resolve();out.mkdir(parents=True,exist_ok=False)
    result={};server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
    sock=socket.socket();sock.bind(('127.0.0.1',0));port=sock.getsockname()[1];sock.close()
    control=out/'control';control.mkdir();profile=out/'profile';profile.mkdir();private=profile/'private-probe.txt';private.write_text('nonsecret fixture')
    process=None;cdp=None;changed=False
    acl_script=ROOT/'validation/Toggle-TestRuntimeAcl.ps1';saved=out/'exe-acl.sddl'
    try:
        with (out/'process.log').open('w',encoding='utf-8')as log:
            process=subprocess.Popen([str(app),'--url='+f'http://127.0.0.1:{server.server_port}/','--velocity-profile='+str(profile),'--velocity-site-check='+str(control),'--remote-debugging-address=127.0.0.1','--remote-debugging-port='+str(port)],stdout=log,stderr=log)
            def target():
                with urllib.request.urlopen(f'http://127.0.0.1:{port}/json/list',timeout=1)as f:return next((t for t in json.load(f)if t.get('type')=='page'),None)
            cdp=CDP(wait(target)['webSocketDebuggerUrl']);wait(lambda:cdp.js("document.title==='Security fixture'"))
            children=psutil.Process(process.pid).children(recursive=True)
            network=next(c for c in children if '--utility-sub-type=network.mojom.NetworkService'in c.cmdline())
            result['network_token']=token_details(network.pid)
            assert result['network_token']['app_container']and result['network_token']['integrity_rid']==4096
            access=access_as(network.pid,{'runtime':app,'private_profile':private})
            assert access['runtime']['read_allowed']and not access['private_profile']['read_allowed'],access
            result['network_access_probe']=access
            changed=True
            subprocess.run(['powershell.exe','-NoProfile','-File',str(acl_script),'-FilePath',str(app),'-SavedAcl',str(saved)],check=True,stdout=subprocess.DEVNULL)
            network.terminate()
            try:cdp.js("fetch('/restart').catch(()=>{});true")
            except Exception:pass
            try:code=process.wait(timeout=4);result['failed_sandbox_restart_exit']=code;assert code==78
            except subprocess.TimeoutExpired:
                fresh=wait(lambda:next((c for c in psutil.Process(process.pid).children(recursive=True)if c.pid!=network.pid and '--utility-sub-type=network.mojom.NetworkService'in c.cmdline()),None))
                result['restarted_network_token']=token_details(fresh.pid)
                assert result['restarted_network_token']['app_container']and result['restarted_network_token']['integrity_rid']==4096
                command=control/'command.json';command.write_text(json.dumps({'action':'close'}));assert process.wait(timeout=10)==0
        result['negative_launches']=[]
        if changed:
            with (out/'missing_runtime_acl.log').open('w')as log:
                code=subprocess.run([str(app),'--velocity-profile='+str(out/'missing-acl-profile'),'--velocity-site-check='+str(control)],stdout=log,stderr=log,timeout=20).returncode
            assert code==78;result['negative_launches'].append({'case':'missing_runtime_acl','exit':code})
        for label,extra in [('unsandboxed_network_child',['--type=utility','--utility-sub-type=network.mojom.NetworkService','--service-sandbox-type=none']),('no_sandbox',['--no-sandbox']),('disable_network_sandbox',['--disable-features=NetworkServiceSandbox']),('profile_in_runtime',['--velocity-profile='+str(app.parent)])]:
            # Restore package before each ordinary startup check.
            if changed:
                subprocess.run(['powershell.exe','-NoProfile','-File',str(acl_script),'-FilePath',str(app),'-SavedAcl',str(saved),'-Restore'],check=True,stdout=subprocess.DEVNULL);changed=False
            command=[str(app),'--velocity-profile='+str(out/(label+'-profile')),'--velocity-site-check='+str(control)]+extra
            with (out/(label+'.log')).open('w')as log:code=subprocess.run(command,stdout=log,stderr=log,timeout=20).returncode
            result['negative_launches'].append({'case':label,'exit':code});assert code==78
        result['passed']=True
    finally:
        if changed:subprocess.run(['powershell.exe','-NoProfile','-File',str(acl_script),'-FilePath',str(app),'-SavedAcl',str(saved),'-Restore'],check=True,stdout=subprocess.DEVNULL)
        if cdp:
            try:cdp.ws.close()
            except Exception:pass
        if process and process.poll()is None:
            for c in psutil.Process(process.pid).children(recursive=True):
                try:c.terminate()
                except psutil.Error:pass
            process.terminate();process.wait(timeout=8)
        server.shutdown();(out/'summary.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
    print(json.dumps(result,ensure_ascii=False,indent=2))
if __name__=='__main__':main()

"""Exercise activation on inert fixture packages, never on a user's profile."""
import argparse,json,subprocess
from pathlib import Path

def main():
    p=argparse.ArgumentParser();p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    root=a.output.resolve();root.mkdir(parents=True,exist_ok=False)
    scripts=Path(__file__).resolve().parents[1]/'packaging';checks=[]
    def run(script,*args,ok=True):
        r=subprocess.run(['powershell.exe','-NoProfile','-File',str(scripts/script),*map(str,args)],capture_output=True,text=True)
        if (r.returncode==0)!=ok:raise AssertionError(r.stdout+r.stderr)
        return r
    packages={}
    for version,cef in [('0.6.0','158.0.7'),('0.6.1','158.0.7'),('0.5.0','157.0.0')]:
        d=root/('runtime-'+version);d.mkdir();packages[version]=d
        for name in ['velocity_cef.exe','libcef.dll']:(d/name).write_text('inert packaging fixture '+version)
        (d/'ENGINE.json').write_text(json.dumps({'cef':cef}))
        run('Seal-Runtime.ps1','-RuntimePath',d,'-Version',version)
    def activate(version,**kw):return run('Activate-Runtime.ps1','-RuntimePath',packages[version],**kw)
    activate('0.6.0');profile=root/'user-data';(profile/'marker.txt').write_text('preserve me')
    activate('0.6.1');pointer=json.loads((root/'active-runtime.json').read_text())
    assert pointer['version']=='0.6.1' and (root/pointer['profile_backup']/'marker.txt').read_text()=='preserve me'
    checks.append('upgrade snapshots profile and activates candidate')
    activate('0.6.0');assert json.loads((root/'active-runtime.json').read_text())['version']=='0.6.0'
    assert (profile/'marker.txt').read_text()=='preserve me';checks.append('same-CEF rollback preserves profile')
    activate('0.5.0',ok=False);assert json.loads((root/'active-runtime.json').read_text())['version']=='0.6.0'
    checks.append('CEF downgrade refused without profile migration')
    d=packages['0.6.1'];binary=d/'libcef.dll';original=binary.read_bytes();binary.write_bytes(original+b'corruption')
    activate('0.6.1',ok=False);binary.write_bytes(original);checks.append('corrupt binary rejected')
    manifest=d/'release-manifest.json';saved=manifest.read_bytes();m=json.loads(saved);m['files'][0]['path']='../user-data/marker.txt';manifest.write_text(json.dumps(m))
    activate('0.6.1',ok=False);manifest.write_bytes(saved);checks.append('manifest path traversal rejected')
    extra=d/'unlisted.txt';extra.write_text('fixture')
    activate('0.6.1',ok=False);checks.append('unlisted file rejected')
    # Keep rejected fixture intact as evidence; VerifyOnly on the good active package.
    run('Activate-Runtime.ps1','-RuntimePath',packages['0.6.0'],'-VerifyOnly')
    assert json.loads((root/'active-runtime.json').read_text())['version']=='0.6.0'
    result={'passed':True,'checks':checks,'scope':'Inert local packages; no online download, signing or executable upgrade tested'}
    (root/'summary.json').write_text(json.dumps(result,indent=2));print(json.dumps(result,indent=2))
if __name__=='__main__':main()

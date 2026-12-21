"""CEF vault integration uses generated dummy credentials and isolated profiles only."""
import sys,time,json,threading,http.server,hashlib,subprocess
from pathlib import Path
P=Path(__file__).resolve().parents[1];R=P.parent.parent;sys.path.insert(0,str(P/'validation'))
from performance_check import Browser
from site_check import wait
out=P/'reports/stage5-0.10.0';out.mkdir(parents=True,exist_ok=True);checks=[]
def check(name,v):checks.append({'check':name,'passed':bool(v)});print(name,bool(v),flush=True);assert v,name
class Handler(http.server.BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  action='https://other.invalid/'if self.path.startswith('/cross-action')else '/submit'
  form=f'<form method="post" action="{action}"><input id="user" autocomplete="username"><input id="pass" type="password" autocomplete="current-password"><button>Sign in</button></form>'
  if self.path.startswith('/ambiguous'):form+=form.replace('id="user"','id="user2"').replace('id="pass"','id="pass2"')
  if self.path.startswith('/frame-only'):form=f'<iframe src="http://127.0.0.1:{other.server_port}/login"></iframe>'
  body=('<!doctype html><meta charset="utf-8"><title>Vault test fixture</title>'+form+'<script>window.fixtureReady=true;window.submissions=0;window.inputEvents=0;document.addEventListener("submit",e=>{e.preventDefault();submissions++});document.addEventListener("input",()=>inputEvents++);</script>').encode();self.send_response(200);self.send_header('Content-Type','text/html');self.send_header('Cache-Control','no-store');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
other=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
for v in [other,server]:threading.Thread(target=v.serve_forever,daemon=True).start()
origin=f'http://127.0.0.1:{server.server_port}';other_origin=f'http://127.0.0.1:{other.server_port}';run=R/'work'/f'vault010-{time.time_ns()}';profile=run/'profile';app=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else P/'runtime-0.10.0/velocity_cef.exe';b=Browser(app,run/'launch',profile,extra_args=('--velocity-ui-check=1',));vaultfile=profile/'password-vault.dat';result={'passed':False,'checks':checks,'dll_sha256':hashlib.sha256(app.with_name('velocity_cef.dll').read_bytes()).hexdigest()}
def state():return b.state()['vault']
def action(c):return b.command('native_action',command=c)
def hashvault():return hashlib.sha256(vaultfile.read_bytes()).hexdigest()
def capture(name):
 subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(P/'validation/Capture-TestWindow.ps1'),'-TargetProcess',str(b.process.pid),'-OutputPath',str(out/(name+'.png'))]+(['-WindowTitle','Пароли и импорт — Mayersttly']if name=='save-password'else[]),check=True,timeout=20)
def native_windows():
 raw=subprocess.check_output(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(P/'validation/Inspect-OwnedWindows.ps1'),'-TargetProcess',str(b.process.pid)])
 return json.loads(raw.decode('utf-8-sig'))['windows']
def native_hotkey(key,p,condition):
 b.command('browser_key',key=key,flags=6);wait(condition)
def fill_fields(p,user='fixture-user',password='Fixture-only secret !42'):
 p.js('document.getElementById("user").value='+json.dumps(user)+';document.getElementById("pass").value='+json.dumps(password)+';true')
def clear_fields(p):p.js('user.value="";pass.value="";true')
def fill_and_wait(p,expected):
 action(71);wait(lambda:not state()['pending']);wait(lambda:p.js('document.getElementById("pass").value')==expected)
try:
 page=b.start(origin+'/login');check('vault starts locked and absent on disk',not state()['unlocked']and not vaultfile.exists());action(66);action(67);check('explicit DPAPI unlock opens empty vault',state()['unlocked']and state()['count']==0)
 action(70);wait(lambda:not state()['pending']);check('empty password is not captured',not state()['dialog']and state()['count']==0)
 b.command('select',index=0);fill_fields(page);native_hotkey(83,page,lambda:state()['dialog']);check('Ctrl+Shift+S opens native save confirmation',True);capture('save-password');action(78);check('cancel save leaves no vault file',not vaultfile.exists());wait(lambda:len(native_windows())==1);check('cancel actually closes native dialog',True)
 action(70);wait(lambda:state()['dialog']);action(77);wait(lambda:state()['count']==1);wait(lambda:len(native_windows())==1);check('save actually closes native dialog',True);data=vaultfile.read_bytes();check('DPAPI envelope contains no fixture password or username',data.startswith(b'MYRVLT01')and b'Fixture-only secret'not in data and b'fixture-user'not in data)
 clear_fields(page);native_hotkey(70,page,lambda:page.js('pass.value')=='Fixture-only secret !42');check('Ctrl+Shift+F fills selected credential',True);check('explicit fill updates username and fires input events',page.js('user.value==="fixture-user"&&inputEvents>=2'));check('fill never submits form',page.js('submissions===0'));check('no credential page bridge installed',page.js('typeof window.mayerVault==="undefined"&&typeof window.cefQuery==="undefined"'))
 before=hashvault();fill_fields(page,password='Do-not-save-on-navigation');action(70);wait(lambda:state()['dialog']);page.navigate(origin+'/changed');action(77);check('navigation before confirmation prevents saving',hashvault()==before)
 page.navigate(other_origin+'/login');clear_fields(page);action(71);check('different origin and port refuses fill',page.js('pass.value===""')and not state()['pending'])
 page.navigate(origin+'/cross-action');clear_fields(page);action(71);wait(lambda:not state()['pending']);check('cross-origin form action refuses fill',page.js('pass.value===""'))
 page.navigate(origin+'/ambiguous');clear_fields(page);action(71);wait(lambda:not state()['pending']);check('ambiguous password forms refuse fill',page.js('pass.value===""&&pass2.value===""'))
 page.navigate(origin+'/frame-only');action(70);wait(lambda:not state()['pending']);check('iframe-only form not captured',not state()['dialog']and state()['count']==1)
 page.navigate(origin+'/login');b.command('native_navigate',url='http://example.test/');wait(lambda:b.state()['tabs'][0]['url'].startswith('http://example.test'));action(71);check('insecure site does not reuse previous fill target',not state()['pending'])
 # Return to localhost and import files created only for this test.
 b.command('native_navigate',url=origin+'/login');wait(lambda:any(t['url']==origin+'/login'for t in b.targets()));page=b.page(origin+'/login');wait(lambda:page.js('window.fixtureReady'));action(66)
 csvfile=run/'fixture-passwords.csv';csvfile.write_text('url,username,password\n'+origin+'/login,fixture-user,Imported dummy password\nhttps://example.test,u2,"two,quotes"\nhttp://unsafe.test,u,p\nhttps://example.test,u2,duplicate-must-be-skipped\n',encoding='utf-8')
 b.command('vault_import',path=str(csvfile),passwords=True);wait(lambda:state()['dialog']);action(78);check('cancel CSV preserves encrypted file',hashvault()==before)
 b.command('vault_import',path=str(csvfile),passwords=True);wait(lambda:state()['dialog']);action(77);wait(lambda:state()['count']==2);check('CSV preserves existing key and deduplicates',state()['count']==2);wait(lambda:len(native_windows())==1);check('import actually closes native dialog',True)
 b.command('select',index=0);clear_fields(page);fill_and_wait(page,'Fixture-only secret !42');check('existing password survives duplicate import',page.js('user.value==="fixture-user"'))
 action(66);capture('password-manager');saved=hashvault();bad=run/'malformed.csv';bad.write_text('url,username,password\nhttps://example.test,u,"unclosed',encoding='utf-8');b.command('vault_import',path=str(bad),passwords=True);check('malformed CSV never changes vault',hashvault()==saved and not state()['dialog'])
 action(72);wait(lambda:state()['dialog']);action(78);check('cancel delete preserves record',state()['count']==2 and hashvault()==saved)
 b.command('vault_select',index=1);action(72);wait(lambda:state()['dialog']);action(77);check('confirmed delete changes vault',state()['count']==1 and hashvault()!=saved)
 html=run/'bookmarks.html';html.write_text('<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><A HREF="https://example.test/?a=1&amp;b=2">Fixture &amp; title</A><DT><A HREF="https://example.test/?a=1&amp;b=2">Duplicate</A><DT><A HREF="javascript:alert(1)">Reject</A></DL>',encoding='utf-8')
 action(68);check('explicit lock removes decrypted records',not state()['unlocked']and state()['count']is None);saved=hashvault();b.command('vault_import',path=str(csvfile),passwords=True);check('locked vault refuses password import',not state()['dialog']and hashvault()==saved)
 b.command('vault_import',path=str(html),passwords=False);wait(lambda:state()['dialog']);action(78);check('cancel bookmark import has no bookmark',not json.loads((profile/'library.json').read_text())['bookmarks'])
 b.command('vault_import',path=str(html),passwords=False);wait(lambda:state()['dialog']);action(77);wait(lambda:bool(json.loads((profile/'library.json').read_text())['bookmarks']));marks=json.loads((profile/'library.json').read_text())['bookmarks'];check('HTML import decodes entities and skips unsafe URLs and duplicates',len(marks)==1 and marks[0]['title']=='Fixture & title'and marks[0]['url'].endswith('?a=1&b=2'))
 # Corruption must never reset/overwrite the existing vault.
 backup=vaultfile.read_bytes();damaged=bytearray(backup);damaged[-1]^=1;vaultfile.write_bytes(damaged);action(67);check('tampered DPAPI vault stays locked and unchanged',not state()['unlocked']and vaultfile.read_bytes()==damaged);vaultfile.write_bytes(backup);action(67);check('restored encrypted vault unlocks',state()['count']==1)
 # Private window must neither unlock nor import the persistent vault.
 saved=hashvault();action(53);control=b.control/'window-2';wait(lambda:(control/'state.json').exists());seq=0
 def private_cmd(cmd,**kw):
  global seq
  seq+=1;(control/'command.json').write_text(json.dumps({'seq':seq,'action':cmd,**kw}));return wait(lambda:(lambda s:s if s['last_command']==seq else None)(json.loads((control/'state.json').read_text())))
 private_cmd('native_action',command=66);private_cmd('native_action',command=67);private_cmd('vault_import',path=str(csvfile),passwords=True);s=json.loads((control/'state.json').read_text())['vault'];check('private window cannot unlock read or import vault',not s['unlocked']and not s['dialog']and hashvault()==saved);private_cmd('close');b.command('focus');b.close()
 b=Browser(app,run/'restart',profile,extra_args=('--velocity-ui-check=1',));page=b.start(origin+'/login');check('restart remains locked',not state()['unlocked']);action(66);action(67);check('DPAPI records survive restart',state()['count']==1);b.command('select',index=0);clear_fields(page);fill_and_wait(page,'Fixture-only secret !42');check('persistent record fills after restart',page.js('user.value==="fixture-user"'))
 action(66);action(69);wait(lambda:state()['dialog']);b.command('vault_fields',username='manual-fixture',password='Manual dummy password');action(77);check('manual native entry is saved encrypted',state()['count']==2 and b'Manual dummy password'not in vaultfile.read_bytes())
 action(69);wait(lambda:state()['dialog']);b.command('vault_expire');check('idle-lock branch closes dialog and removes decrypted records',not state()['unlocked']and not state()['dialog']);action(67);check('unlock after idle lock preserves saved records',state()['count']==2)
 blocked_temp=profile/'password-vault.dat.tmp';blocked_temp.mkdir();old_hash=hashvault();action(69);wait(lambda:state()['dialog']);b.command('vault_fields',username='must-not-persist',password='Another dummy password');action(77);check('failed encrypted write preserves file and records',state()['count']==2 and hashvault()==old_hash);blocked_temp.rmdir()
 result['passed']=True
finally:
 try:b.close()
 finally:
  server.shutdown();other.shutdown();(out/'vault-checks.json').write_text(json.dumps(result,ensure_ascii=False,indent=2),encoding='utf-8')
print('Vault checks passed',len(checks),flush=True)

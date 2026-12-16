"""Read-only IVirtualDesktopManager guard for owned browser tests; no desktop switching."""
import ctypes as C,uuid,os,json
from ctypes import wintypes as W
class GUID(C.Structure):
 _fields_=[('data',C.c_ubyte*16)]
 @classmethod
 def of(cls,value):return cls((C.c_ubyte*16).from_buffer_copy(uuid.UUID(value).bytes_le))
 def text(self):return str(uuid.UUID(bytes_le=bytes(self.data)))
class DesktopGuard:
 def __init__(self,desktop=None):
  self.ole=C.OleDLL('ole32');self.user=C.WinDLL('user32',use_last_error=True)
  self.ole.CoInitializeEx.argtypes=[C.c_void_p,W.DWORD];self.ole.CoInitializeEx.restype=C.c_long
  # HRESULT conversion is explicit so an already-initialized apartment is supported.
  try:self.ole.CoInitializeEx(None,2)
  except OSError as e:
   if getattr(e,'winerror',0)&0xffffffff!=0x80010106:raise
  self.ptr=C.c_void_p();cls=GUID.of('aa509086-5ca9-4c25-8f95-589d3c07b48a');iid=GUID.of('a5cd92ff-29be-454c-8d04-d82879fb3f1b')
  self.ole.CoCreateInstance.argtypes=[C.POINTER(GUID),C.c_void_p,W.DWORD,C.POINTER(GUID),C.POINTER(C.c_void_p)]
  self.ole.CoCreateInstance(C.byref(cls),None,1,C.byref(iid),C.byref(self.ptr))
  vt=C.cast(self.ptr,C.POINTER(C.POINTER(C.c_void_p))).contents
  self.get_id=C.WINFUNCTYPE(C.c_long,C.c_void_p,W.HWND,C.POINTER(GUID))(vt[4])
  self.on_current=C.WINFUNCTYPE(C.c_long,C.c_void_p,W.HWND,C.POINTER(W.BOOL))(vt[3])
  self.user.GetForegroundWindow.restype=W.HWND
  self.user.GetWindowThreadProcessId.argtypes=[W.HWND,C.POINTER(W.DWORD)]
  self.user.IsWindowVisible.argtypes=[W.HWND];self.user.IsWindowVisible.restype=W.BOOL
  self.user.IsWindow.argtypes=[W.HWND];self.user.IsWindow.restype=W.BOOL
  self.user.GetWindowTextLengthW.argtypes=[W.HWND];self.user.GetWindowTextLengthW.restype=C.c_int
  self.user.GetAncestor.argtypes=[W.HWND,W.UINT];self.user.GetAncestor.restype=W.HWND
  self.callback=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
  self.user.EnumWindows.argtypes=[self.callback,W.LPARAM]
  self.probe=None
  if desktop is None:
   # An owned, transparent, nonactivating window supplies a stable desktop anchor.
   # Foreground HWND can be null/transient after the preceding test window closes.
   self.user.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,W.HWND,W.HMENU,W.HINSTANCE,C.c_void_p]
   self.user.CreateWindowExW.restype=W.HWND
   self.user.SetLayeredWindowAttributes.argtypes=[W.HWND,W.DWORD,C.c_ubyte,W.DWORD]
   self.user.ShowWindow.argtypes=[W.HWND,C.c_int];self.user.DestroyWindow.argtypes=[W.HWND]
   self.probe=self.user.CreateWindowExW(0x00080000,'STATIC','Mayersttly stage 6 desktop anchor',0x00cf0000,0,0,1,1,None,None,None,None)
   if not self.probe:raise C.WinError(C.get_last_error())
   self.user.SetLayeredWindowAttributes(self.probe,0,0,2);self.user.ShowWindow(self.probe,4)
   import time,atexit
   atexit.register(lambda:self.user.DestroyWindow(self.probe))
   for attempt in range(20):
    try:desktop=self.id(self.probe);break
    except (OSError,RuntimeError):
     if attempt==19:raise
     time.sleep(.05)
  self.desktop=desktop;self.observations=[]
 def id(self,hwnd,allow_empty=False):
  value=GUID();hr=self.get_id(self.ptr,hwnd,C.byref(value))
  if hr<0:raise OSError('GetWindowDesktopId HRESULT '+hex(hr&0xffffffff))
  text=value.text()
  if text==str(uuid.UUID(int=0)) and not allow_empty:raise RuntimeError('No unambiguous desktop identifier')
  return text
 def foreground_id(self):return self.id(self.user.GetForegroundWindow())
 def ensure_current(self):
  active=W.BOOL();hr=self.on_current(self.ptr,self.probe,C.byref(active))
  if hr<0:raise RuntimeError('Desktop query failed HRESULT '+hex(hr&0xffffffff))
  if not active.value:raise RuntimeError('User changed desktop; refusing another test launch')
 def check_owned(self,browser,startup=False):
  if not browser.process or browser.process.poll() is not None:return
  import psutil
  if os.path.normcase(psutil.Process(browser.process.pid).exe())!=os.path.normcase(str(browser.app.resolve())):raise RuntimeError('Unexpected process identity')
  rows=[];failure=[]
  @self.callback
  def each(hwnd,_):
   pid=W.DWORD();self.user.GetWindowThreadProcessId(hwnd,C.byref(pid))
   if pid.value==browser.process.pid and self.user.IsWindowVisible(hwnd) and self.user.GetWindowTextLengthW(hwnd)>0:
    try:
     anchor=self.user.GetAncestor(hwnd,3) or hwnd
     owner_pid=W.DWORD();self.user.GetWindowThreadProcessId(anchor,C.byref(owner_pid))
     if owner_pid.value!=browser.process.pid:raise RuntimeError('Unexpected root-owner identity')
     desktop=self.id(anchor,allow_empty=True);active=W.BOOL();hr=self.on_current(self.ptr,anchor,C.byref(active))
     managed=desktop!=str(uuid.UUID(int=0))
     rows.append({'hwnd':int(hwnd),'root_owner':int(anchor),'desktop':desktop,'managed':managed,'current':bool(active.value)})
     if hr<0 or (managed and desktop!=self.desktop):failure.append('Owned window is not on the captured current desktop')
    except Exception as e:
     if self.user.IsWindow(hwnd) and self.user.IsWindowVisible(hwnd):failure.append(str(e))
   return True
  self.user.EnumWindows(each,0)
  if rows and any(not r['managed'] for r in rows) and not any(r['managed'] and r['desktop']==self.desktop for r in rows):
   if startup:return []
   failure.append('Unmanaged dialog without a verified owned main window')
  if failure:raise RuntimeError('; '.join(failure))
  if rows:self.observations.append({'pid':browser.process.pid,'windows':rows})
  if len(self.observations)>1000:self.observations=self.observations[-1000:]
  return rows
if __name__=='__main__':print(json.dumps({'desktop':DesktopGuard().desktop}))

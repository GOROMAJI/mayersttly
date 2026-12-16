using System;
using System.IO;
using System.IO.Compression;
using System.Diagnostics;
using System.Collections.Generic;
using System.Reflection;
using System.Security.Cryptography;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using System.Threading.Tasks;
using Microsoft.Win32;
[assembly: System.Reflection.AssemblyVersion("0.19.3.0")]
[assembly: System.Reflection.AssemblyFileVersion("0.19.3.0")]
class Setup {
 const string Key=@"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mayersttly";
 const string Version="0.19.3";
 static string Root,Profile;static bool Test,Silent;
 static string Q(string value){return "'"+value.Replace("'","''")+"'";}
 static void PS(string script){
  var p=Process.Start(new ProcessStartInfo(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System),@"WindowsPowerShell\v1.0\powershell.exe"),"-NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand "+Convert.ToBase64String(System.Text.Encoding.Unicode.GetBytes("$ErrorActionPreference='Stop';"+script))){UseShellExecute=false,CreateNoWindow=true});
  p.WaitForExit();if(p.ExitCode!=0)throw new Exception("Windows preparation failed ("+p.ExitCode+").");
 }
 static void SafeTree(string path){
  for(var d=new DirectoryInfo(path);d!=null;d=d.Parent)if(d.Exists&&(d.Attributes&FileAttributes.ReparsePoint)!=0)throw new Exception("Directory links are not allowed.");
 }
 static string Hash(string path){using(var s=SHA256.Create())using(var f=File.OpenRead(path))return BitConverter.ToString(s.ComputeHash(f)).Replace("-","").ToLowerInvariant();}
 static void Verify(string root){
  var json=new JavaScriptSerializer(){MaxJsonLength=16000000};
  string runtime=Path.Combine(root,"runtime-"+Version);
  var m=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(Path.Combine(runtime,"release-manifest.json")));
  var expected=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
  foreach(Dictionary<string,object> e in (System.Collections.IEnumerable)m["files"]){
   string path=Path.GetFullPath(Path.Combine(runtime,(string)e["path"]));
   if(!path.StartsWith(runtime+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase)||!expected.Add(path))throw new Exception("Invalid package path");
   if(!File.Exists(path)||new FileInfo(path).Length!=Convert.ToInt64(e["bytes"])||Hash(path)!=(string)e["sha256"])throw new Exception("Package checksum failed: "+(string)e["path"]);
  }
  foreach(string f in Directory.GetFiles(runtime,"*",SearchOption.AllDirectories))if(Path.GetFileName(f)!="release-manifest.json"&&!expected.Contains(f))throw new Exception("Unexpected runtime file");
 }
 static void Extract(string target){
  using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("payload.zip")){
   if(stream==null)throw new Exception("Payload missing");
   using(var zip=new ZipArchive(stream,ZipArchiveMode.Read))foreach(var entry in zip.Entries){
    string path=Path.GetFullPath(Path.Combine(target,entry.FullName));
    if(!path.StartsWith(target+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))throw new Exception("Unsafe archive path");
    Directory.CreateDirectory(Path.GetDirectoryName(path));entry.ExtractToFile(path,false);
   }
  }
 }
 static int FailAfter=-1;
 static string Inside(string root,string relative){string path=Path.GetFullPath(Path.Combine(root,relative));if(Path.IsPathRooted(relative)||!path.StartsWith(root+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))throw new Exception("Invalid installation inventory");SafeTree(Path.GetDirectoryName(path));return path;}
 static void CheckClosed(){foreach(var proc in Process.GetProcessesByName("velocity_cef"))try{if(proc.MainModule.FileName.StartsWith(Root+"\\",StringComparison.OrdinalIgnoreCase))throw new InvalidOperationException("Закройте Mayersttly перед обновлением. Профиль будет сохранён.");}catch(System.ComponentModel.Win32Exception){throw new Exception("Не удалось проверить процессы браузера. Закройте браузер и повторите обновление.");}}
 static void Install(){
  SafeTree(Root);SafeTree(Profile);CheckClosed();bool existing=Directory.Exists(Root)&&Directory.GetFileSystemEntries(Root).Length>0;
  var oldInventory=new List<string>();
  if(existing){
   foreach(string required in new[]{"installed-files.txt","active-runtime.json","profile-path.txt","install-mode.txt"})if(!File.Exists(Path.Combine(Root,required)))throw new Exception("Папка не является установленным Mayersttly. Выберите другую папку.");
   if((File.ReadAllText(Path.Combine(Root,"install-mode.txt"))=="test")!=Test)throw new Exception("Installation mode mismatch");
   var previous=new JavaScriptSerializer().Deserialize<Dictionary<string,object>>(File.ReadAllText(Path.Combine(Root,"active-runtime.json")));
   System.Version oldVersion;if(!System.Version.TryParse((string)previous["version"],out oldVersion)||oldVersion>new System.Version(Version))throw new Exception("Нельзя установить более старую версию поверх новой.");
   Profile=File.ReadAllText(Path.Combine(Root,"profile-path.txt")).Trim();if(!Path.IsPathRooted(Profile)||Profile.StartsWith(Root+"\\",StringComparison.OrdinalIgnoreCase))throw new Exception("Invalid existing profile path");SafeTree(Profile);
   oldInventory.AddRange(File.ReadAllLines(Path.Combine(Root,"installed-files.txt")));foreach(string rel in oldInventory)Inside(Root,rel);
  }
  Directory.CreateDirectory(Root);string stage=Root+".stage-"+Guid.NewGuid().ToString("N"),backup=Root+".rollback-"+Guid.NewGuid().ToString("N"),marker=Root+".updating";
  if(File.Exists(marker))throw new Exception("Обнаружено незавершённое обновление. Сохраните папку .rollback и обратитесь к журналу обновления.");
  Directory.CreateDirectory(stage);Directory.CreateDirectory(backup);var changed=new List<string>();bool committed=false,rolledBack=false;FileStream updateLock=null;
  try{
   updateLock=new FileStream(marker,FileMode.CreateNew,FileAccess.Write,FileShare.None);
   Extract(stage);Verify(stage);CheckClosed();
   File.WriteAllText(Path.Combine(stage,"profile-path.txt"),Profile);
   File.WriteAllText(Path.Combine(stage,"active-runtime.json"),new JavaScriptSerializer().Serialize(new {format=1,version=Version,runtime="runtime-"+Version,manifest_sha256=Hash(Path.Combine(stage,"runtime-"+Version,"release-manifest.json"))}));
   File.WriteAllText(Path.Combine(stage,"install-mode.txt"),Test?"test":"user");
   var files=new List<string>();foreach(string file in Directory.GetFiles(stage,"*",SearchOption.AllDirectories))files.Add(file.Substring(stage.Length+1));
   // Only the install inventory is owned by the updater. Unknown files are retained.
   var known=new HashSet<string>(oldInventory,StringComparer.OrdinalIgnoreCase);foreach(string n in new[]{"profile-path.txt","active-runtime.json","install-mode.txt","installed-files.txt"})known.Add(n);
   foreach(string rel in files){string dest=Inside(Root,rel);if(File.Exists(dest)&&existing&&!known.Contains(rel))throw new Exception("Обновление не заменяет неизвестный файл: "+rel);}
   var inventory=new HashSet<string>(files,StringComparer.OrdinalIgnoreCase);foreach(string rel in oldInventory)if(File.Exists(Inside(Root,rel)))inventory.Add(rel);
   File.WriteAllLines(Path.Combine(stage,"installed-files.txt"),new List<string>(inventory));files.Add("installed-files.txt");
   foreach(string rel in files){string dest=Inside(Root,rel),saved=Inside(backup,rel);Directory.CreateDirectory(Path.GetDirectoryName(dest));Directory.CreateDirectory(Path.GetDirectoryName(saved));if(File.Exists(dest))File.Move(dest,saved);changed.Add(rel);File.Move(Inside(stage,rel),dest);if(Test&&FailAfter>=0&&changed.Count>=FailAfter)throw new Exception("Injected update failure");}
   PS("& "+Q(Path.Combine(Root,"packaging","Prepare-Runtime.ps1"))+" -RuntimePath "+Q(Path.Combine(Root,"runtime-"+Version))+" -ProfilePath "+Q(Profile));
   Verify(Root);committed=true;
   // Delete obsolete owned files only after the new runtime and pointer are valid.
   var keep=new HashSet<string>(files,StringComparer.OrdinalIgnoreCase);
   foreach(string rel in oldInventory)if(!keep.Contains(rel))try{string file=Inside(Root,rel);if(File.Exists(file))File.Delete(file);}catch(IOException){}catch(UnauthorizedAccessException){}
   var finalInventory=new List<string>();foreach(string rel in inventory)if(File.Exists(Inside(Root,rel)))finalInventory.Add(rel);File.WriteAllLines(Path.Combine(Root,"installed-files.txt"),finalInventory);
   if(!Test){
    using(var key=Registry.CurrentUser.CreateSubKey(Key)){key.SetValue("DisplayName","Mayersttly (Development)");key.SetValue("DisplayVersion",Version);key.SetValue("Publisher","Mayersttly contributors");key.SetValue("InstallLocation",Root);key.SetValue("DisplayIcon",Path.Combine(Root,"mayersttly.ico"));key.SetValue("UninstallString","\""+Path.Combine(Root,"Uninstall.exe")+"\" /uninstall");key.SetValue("NoModify",1);key.SetValue("NoRepair",1);}
    string menu=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs),"Mayersttly.lnk"),desktop=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),"Mayersttly.lnk");
    PS("$w=New-Object -ComObject WScript.Shell;foreach($p in @("+Q(menu)+","+Q(desktop)+")){$s=$w.CreateShortcut($p);$s.TargetPath="+Q(Path.Combine(Root,"Mayersttly.exe"))+";$s.WorkingDirectory="+Q(Root)+";$s.IconLocation="+Q(Path.Combine(Root,"mayersttly.ico"))+";$s.Save()}");
   }
  }catch{
   if(!committed){for(int i=changed.Count-1;i>=0;i--){string rel=changed[i],dest=Inside(Root,rel),saved=Inside(backup,rel);if(File.Exists(dest))File.Delete(dest);if(File.Exists(saved)){Directory.CreateDirectory(Path.GetDirectoryName(dest));File.Move(saved,dest);}}rolledBack=true;}
   throw;
  }finally{
   if(updateLock!=null){updateLock.Dispose();if((committed||rolledBack)&&File.Exists(marker))File.Delete(marker);}
   SafeTree(stage);SafeTree(backup);if(Directory.Exists(stage))Directory.Delete(stage,true);if((committed||rolledBack)&&Directory.Exists(backup))Directory.Delete(backup,true);
  }
 }
 static void Uninstall(){
  Root=AppDomain.CurrentDomain.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar);SafeTree(Root);if(File.Exists(Root+".updating"))throw new Exception("Дождитесь завершения обновления перед удалением.");
  if(!File.Exists(Path.Combine(Root,"installed-files.txt")))throw new Exception("Installation inventory missing.");
  Test=File.ReadAllText(Path.Combine(Root,"install-mode.txt"))=="test";
  foreach(var proc in Process.GetProcessesByName("velocity_cef"))try{if(proc.MainModule.FileName.StartsWith(Root+"\\",StringComparison.OrdinalIgnoreCase))throw new InvalidOperationException("Close Mayersttly before uninstalling.");}catch(System.ComponentModel.Win32Exception){throw new Exception("Unable to check running browser. Close it before uninstalling.");}
  var paths=File.ReadAllLines(Path.Combine(Root,"installed-files.txt"));
  // Validate all paths before deleting anything. Never recursively delete an install root.
  foreach(string rel in paths){string path=Path.GetFullPath(Path.Combine(Root,rel));if(!path.StartsWith(Root+"\\",StringComparison.OrdinalIgnoreCase))throw new Exception("Invalid uninstall inventory");SafeTree(Path.GetDirectoryName(path));}
  string self=Assembly.GetExecutingAssembly().Location;
  foreach(string rel in paths){string p=Path.Combine(Root,rel);if(!p.Equals(self,StringComparison.OrdinalIgnoreCase)&&File.Exists(p))File.Delete(p);}
  foreach(string name in new[]{"installed-files.txt","profile-path.txt","active-runtime.json","install-mode.txt"}){string p=Path.Combine(Root,name);if(File.Exists(p))File.Delete(p);}
  var dirs=Directory.GetDirectories(Root,"*",SearchOption.AllDirectories);Array.Sort(dirs,(a,b)=>b.Length.CompareTo(a.Length));foreach(string d in dirs)if(Directory.GetFileSystemEntries(d).Length==0)Directory.Delete(d);
  if(!Test){
   using(var key=Registry.CurrentUser.OpenSubKey(Key))if(key!=null&&(string)key.GetValue("InstallLocation")==Root)Registry.CurrentUser.DeleteSubKeyTree(Key);
   PS("$w=New-Object -ComObject WScript.Shell;foreach($p in @("+Q(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs),"Mayersttly.lnk"))+","+Q(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),"Mayersttly.lnk"))+")){if(Test-Path -LiteralPath $p){if($w.CreateShortcut($p).TargetPath -eq "+Q(Path.Combine(Root,"Mayersttly.exe"))+"){Remove-Item -LiteralPath $p}}}");
  }
  // Wait for this uninstaller, then remove only its executable and the empty install folder.
  string command="$ErrorActionPreference='Stop';Wait-Process -Id "+Process.GetCurrentProcess().Id+" -ErrorAction SilentlyContinue;Remove-Item -LiteralPath "+Q(self)+" -Force;if((Get-ChildItem -LiteralPath "+Q(Root)+" -Force|Measure-Object).Count -eq 0){Remove-Item -LiteralPath "+Q(Root)+"}";
  Process.Start(new ProcessStartInfo("powershell.exe","-NoProfile -NonInteractive -EncodedCommand "+Convert.ToBase64String(System.Text.Encoding.Unicode.GetBytes(command))){UseShellExecute=false,CreateNoWindow=true});
 }
 [STAThread] static int Main(string[] args){
  Root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs","Mayersttly");
  Profile=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Mayersttly","User Data");
  bool uninstall=Array.IndexOf(args,"/uninstall")>=0;Silent=Array.IndexOf(args,"/silent")>=0;
  foreach(string a in args)if(a.StartsWith("/test-root=")){Test=true;Root=Path.Combine(Path.GetFullPath(a.Substring(11)),"app");Profile=Path.Combine(Path.GetFullPath(a.Substring(11)),"profile");}
  if(Test)foreach(string a in args)if(a.StartsWith("/test-fail-after="))FailAfter=int.Parse(a.Substring(17));
  try {
   if(Silent){if(uninstall)Uninstall();else Install();return 0;}
   Application.EnableVisualStyles();var f=new Form(){Text=uninstall?"Удаление Mayersttly":"Mayersttly Setup 0.19.3",Width=620,Height=330,MaximizeBox=false,FormBorderStyle=FormBorderStyle.FixedDialog,StartPosition=FormStartPosition.CenterScreen};
   var label=new Label(){Left=24,Top=22,Width=555,Height=175,Text=uninstall?"Удалить Mayersttly?\n\nЗакладки, история и пароли останутся в профиле пользователя.":"Mayersttly — версия разработки 0.19.3\n\nУстановка для текущего пользователя:\n"+Root+"\n\nЕсли браузер уже установлен, setup обновит его. Профиль, настройки и ваши файлы сохранятся."};
   var b=new Button(){Left=350,Top=225,Width=210,Height=35,Text=uninstall?"Удалить":File.Exists(Path.Combine(Root,"active-runtime.json"))?"Обновить":"Установить"};
   f.BackColor=System.Drawing.Color.FromArgb(17,17,26);f.ForeColor=System.Drawing.Color.FromArgb(238,234,227);f.Font=new System.Drawing.Font("Segoe UI",10);f.Icon=System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location);label.Font=new System.Drawing.Font("Segoe UI",10);label.ForeColor=f.ForeColor;b.FlatStyle=FlatStyle.Flat;b.FlatAppearance.BorderSize=0;b.BackColor=System.Drawing.Color.FromArgb(213,147,165);b.ForeColor=System.Drawing.Color.FromArgb(30,20,27);f.Controls.Add(label);f.Controls.Add(b);bool busy=false,complete=false;f.FormClosing+=(s,e)=>{if(busy)e.Cancel=true;};
   b.Click+=async(s,e)=>{if(complete){f.Close();return;}busy=true;b.Enabled=false;label.Text="Подождите: "+(uninstall?"удаление":"распаковка и проверка файлов")+"…";try{await Task.Run(()=>{if(uninstall)Uninstall();else Install();});busy=false;complete=true;label.Text=uninstall?"Приложение удалено. Профиль сохранён.":"Mayersttly установлен или обновлён. Профиль сохранён. Запустите браузер через ярлык на рабочем столе или в меню Пуск.";b.Text="Готово";b.Enabled=true;}catch(Exception ex){busy=false;MessageBox.Show(ex.Message,"Mayersttly Setup");f.Close();}};
   Application.Run(f);return 0;
  }catch(Exception e){if(Silent)File.WriteAllText(Path.Combine(Path.GetTempPath(),"mayersttly-setup-error.txt"),e.ToString());else MessageBox.Show(e.Message,"Mayersttly Setup");return 1;}
 }
}

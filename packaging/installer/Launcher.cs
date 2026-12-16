using System;
using System.IO;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Web.Script.Serialization;
using System.Collections.Generic;
using System.Windows.Forms;
[assembly: System.Reflection.AssemblyVersion("0.19.3.0")]
[assembly: System.Reflection.AssemblyFileVersion("0.19.3.0")]
class Launcher {
 [STAThread] static void Main() {
  try {
   string root=AppDomain.CurrentDomain.BaseDirectory;
   if(File.Exists(root.TrimEnd(Path.DirectorySeparatorChar)+".updating"))throw new Exception("Дождитесь завершения обновления Mayersttly.");
   var json=new JavaScriptSerializer();
   var pointer=json.Deserialize<Dictionary<string,object>>(File.ReadAllText(Path.Combine(root,"active-runtime.json")));
   string runtime=(string)pointer["runtime"];
   if(runtime!="runtime-0.19.3")throw new Exception("Unexpected runtime");
   string manifest=Path.Combine(root,runtime,"release-manifest.json");
   string hash;using(var sha=SHA256.Create())using(var stream=File.OpenRead(manifest))hash=BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","").ToLowerInvariant();
   if(hash!=(string)pointer["manifest_sha256"])throw new Exception("Package manifest changed");
   string profile=File.ReadAllText(Path.Combine(root,"profile-path.txt")).Trim();
   if(!Path.IsPathRooted(profile)||profile.Contains("\""))throw new Exception("Invalid profile");
   var info=new ProcessStartInfo(Path.Combine(root,runtime,"velocity_cef.exe"));
   info.WorkingDirectory=Path.Combine(root,runtime);
   info.Arguments="--velocity-profile=\""+profile+"\" --log-file=\""+Path.Combine(profile,"cef.log")+"\"";
   Process.Start(info);
  } catch(Exception e){MessageBox.Show(e.Message,"Mayersttly",MessageBoxButtons.OK,MessageBoxIcon.Error);}
 }
}

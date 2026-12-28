using LibreHardwareMonitor.Hardware;
using System.Security.Principal;
using System.Text.Json;
using System.Runtime.Versioning;using System.Runtime.InteropServices;
[assembly:SupportedOSPlatform("windows")]
var admin = new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator);
var provider = args.Contains("--shared-provider");var stream = provider || args.Contains("--stream");var share = provider || args.Contains("--share");
Dictionary<string,object?> Result(string status)=>new(){["cpu_temp"]=null,["cpu_mhz"]=null,["cpu_power"]=null,["cpu_fan"]=null,["board_temp"]=null,["storage_temp"]=null,["status"]=status};
bool HasDependencies(params string[] files){try{if(!files.All(f=>File.Exists(Path.Combine(AppContext.BaseDirectory,f))))return false;foreach(var f in files){var p=Path.Combine(AppContext.BaseDirectory,f);var name=System.Reflection.AssemblyName.GetAssemblyName(p);if(!AppDomain.CurrentDomain.GetAssemblies().Any(a=>a.GetName().Name==name.Name))System.Runtime.Loader.AssemblyLoadContext.Default.LoadFromAssemblyPath(p);}return true;}catch{return false;}}
void Output(Dictionary<string,object?> result){if(provider)return;Console.WriteLine(JsonSerializer.Serialize(result));Console.Out.Flush();}
string? Arg(string name){var i=Array.IndexOf(args,name);return i>=0&&i+1<args.Length?args[i+1]:null;}
int.TryParse(Arg("--owner-pid"),out var ownerPid);long.TryParse(Arg("--owner-start-utc-ms"),out var ownerStart);
bool OwnerAlive(){
 if(ownerPid<=0||ownerStart<=0)return !provider;
 try{using var p=System.Diagnostics.Process.GetProcessById(ownerPid);var start=new DateTimeOffset(p.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds();if(p.HasExited||Math.Abs(start-ownerStart)>1000)return false; if(!Native.OpenProcessToken(p.Handle,0x0008,out var token))return false;try{using var owner=new WindowsIdentity(token);using var current=WindowsIdentity.GetCurrent();return owner.User!=null&&current.User!=null&&owner.User.Equals(current.User);}finally{Native.CloseHandle(token);}}catch{return false;}
}
bool PhysicalPresent(){try{return System.Diagnostics.Process.GetProcessesByName("MoniknatorRust").Length>0||System.Diagnostics.Process.GetProcessesByName("moniknator").Length>0;}catch{return true;}}
string? SharedDir(){
 try{var local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
 if(string.IsNullOrEmpty(local)||!Path.IsPathFullyQualified(local))return null;
 var d=Path.Combine(local,"MoniknatorRust");
 // Refuse to write across reparse points; inherit the user's LocalAppData ACL.
 for(var check=new DirectoryInfo(d);check!=null;check=check.Parent)if(check.Exists&&(check.Attributes&FileAttributes.ReparsePoint)!=0)return null;
 Directory.CreateDirectory(d);if((File.GetAttributes(d)&FileAttributes.ReparsePoint)!=0)return null;
 return d;}catch{return null;}
}
void Status(string status,string? detail=null){
 if(!provider)return;var dir=SharedDir();if(dir==null)return;
 var payload=new Dictionary<string,object?>{{"schema",1},{"unix_ms",DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()},{"status",status}};
 if(detail!=null)payload["detail"]=detail;
 var bytes=JsonSerializer.SerializeToUtf8Bytes(payload);if(bytes.Length>1024)return;
 var tmp=Path.Combine(dir,"shared-provider-status-v1.tmp");var dst=Path.Combine(dir,"shared-provider-status-v1.json");
 try{try{File.Delete(tmp);}catch{}using(var f=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){f.Write(bytes);f.Flush();}File.Move(tmp,dst,true);}catch{try{File.Delete(tmp);}catch{}}
}
void Fail(string code,int exitCode){Status(code);Environment.ExitCode=exitCode;}
void ClearShared(){if(!share)return;var d=SharedDir();if(d==null)return;try{File.Delete(Path.Combine(d,"shared-sensors-v1.json"));File.Delete(Path.Combine(d,"shared-sensors-v1.tmp"));}catch{}}
void PublishShared(Dictionary<string,object?> result){
 if(!share)return;var d=SharedDir();if(d==null)return;
 var snapshot=new Dictionary<string,object?>{{"schema",1},{"unix_ms",DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()},{"source","LHM"}};
 foreach(var (key,lo,hi) in new (string,float,float)[]{("cpu_temp",0.01f,150f),("cpu_power",0.01f,1000f),("cpu_fan",0f,50000f),("cpu_mhz",1f,20000f)})
  if(result.TryGetValue(key,out var value)&&value is float x&&float.IsFinite(x)&&x>=lo&&x<=hi)snapshot[key]=x;
 var bytes=JsonSerializer.SerializeToUtf8Bytes(snapshot);if(bytes.Length>2048)return;
 var tmp=Path.Combine(d,"shared-sensors-v1.tmp");var dst=Path.Combine(d,"shared-sensors-v1.json");
 try{using(var f=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){f.Write(bytes);f.Flush();}File.Move(tmp,dst,true);}
 catch{try{File.Delete(tmp);}catch{}}
}
if(!admin){Output(Result("LHM CPU needs administrator"));Fail("admin_required",2);return;}
if(provider&&!OwnerAlive()){Fail("invalid_owner",3);return;}if(provider&&PhysicalPresent()){Fail("physical_active",4);return;}
EventWaitHandle? stopEvent=null;
if(provider&&Arg("--stop-event") is string stopName){
 var expected=@"Local\VirtualMoniknatorSensorsStop-"+ownerPid+"-"+ownerStart;
 if(stopName!=expected){Fail("invalid_stop_event",5);return;}
 try{stopEvent=EventWaitHandle.OpenExisting(expected);}catch{Fail("stop_event_denied",5);return;}
}
bool StopRequested(){try{return stopEvent?.WaitOne(0)==true;}catch{return true;}}if(provider&&StopRequested()){Status("stopped");stopEvent?.Dispose();return;}
// A single low-level LHM owner, shared by physical/virtual applications in this Windows session.
Mutex? arbiter=null;bool owns=false;
try{arbiter=new Mutex(false,@"Local\MoniknatorHardwareSensorsV1");try{owns=arbiter.WaitOne(0);}catch(AbandonedMutexException){owns=true;}}catch{}
if(!owns){Output(Result("LHM shared provider active"));Fail("mutex_busy",6);arbiter?.Dispose();stopEvent?.Dispose();return;}
try {
 if(share)ClearShared();Status("started");
 var c = new Computer { IsCpuEnabled=true,IsGpuEnabled=false };
 c.Open();
 // Optional groups cannot break CPU measurements if their upstream dependencies are unavailable.
 if(HasDependencies("System.Management.dll","System.IO.Ports.dll","BlackSharp.Core.dll","HidSharp.dll","RAMSPDToolkit-NDD.dll"))try{c.IsMotherboardEnabled=true;}catch{}
 if(HasDependencies("System.Management.dll","BlackSharp.Core.dll","DiskInfoToolkit.dll"))try{c.IsStorageEnabled=true;}catch{}
 try {
  int tick=0;float? savedDiskTemp=null;float? savedFan=null;float? savedBoard=null;
  do {
    if(!OwnerAlive()){Status("owner_exited");break;}if(provider&&PhysicalPresent()){Status("yielded");break;}if(provider&&StopRequested()){Status("stopped");break;}
    var result=Result("LHM sensor unavailable");
    foreach(var hw in c.Hardware.Where(h=>h.HardwareType==HardwareType.Cpu)) {
      hw.Update();foreach(var sub in hw.SubHardware)sub.Update();
      var sensors=hw.Sensors.Concat(hw.SubHardware.SelectMany(s=>s.Sensors)).ToArray();
      float? Read(SensorType type,Func<string,bool> match) => sensors.Where(s=>s.SensorType==type&&match(s.Name)&&s.Value.HasValue&&float.IsFinite(s.Value.Value)&&s.Value.Value>0).Select(s=>(float?)s.Value!.Value).FirstOrDefault();
      string Lower(string s)=>s.ToLowerInvariant();
      var temp=Read(SensorType.Temperature,s=>Lower(s).Contains("tctl")||Lower(s).Contains("tdie"))
        ?? Read(SensorType.Temperature,s=>Lower(s).Contains("package")||Lower(s).Contains("core average"))
        ?? Read(SensorType.Temperature,s=>true);
      var clock=sensors.Where(s=>s.SensorType==SensorType.Clock&&Lower(s.Name).Contains("core")&&s.Value is >0).Select(s=>s.Value!.Value).ToArray();
      var power=Read(SensorType.Power,s=>Lower(s).Contains("package")||Lower(s).Contains("ppt"));
      result["cpu_temp"]=temp is >0 and <150?temp:null;
      result["cpu_mhz"]=clock.Length>0?clock.Average():null;
      result["cpu_power"]=power is >0 and <500?power:null;
    }
    try{if(tick%3==0)foreach(var board in c.Hardware.Where(h=>h.HardwareType==HardwareType.Motherboard)){
      board.Update();foreach(var sub in board.SubHardware)sub.Update();
      var all=board.Sensors.Concat(board.SubHardware.SelectMany(s=>s.Sensors)).ToArray();
      var fan=all.FirstOrDefault(x=>x.SensorType==SensorType.Fan&&x.Name.Contains("CPU",StringComparison.OrdinalIgnoreCase)&&x.Value is >0);
      var temp=all.FirstOrDefault(x=>x.SensorType==SensorType.Temperature&&(x.Name.Contains("System",StringComparison.OrdinalIgnoreCase)||x.Name.Contains("Motherboard",StringComparison.OrdinalIgnoreCase))&&x.Value is >0 and <150);
      savedFan=fan?.Value;savedBoard=temp?.Value;
    }}catch{}
    try{if(tick++%12==0){var temps=new List<float>();foreach(var disk in c.Hardware.Where(h=>h.HardwareType==HardwareType.Storage)){disk.Update();foreach(var sensor in disk.Sensors){if(sensor.SensorType==SensorType.Temperature&&sensor.Value is >0 and <150){temps.Add(sensor.Value.Value);}}}savedDiskTemp=temps.Count>0?temps.Max():null;}}catch{savedDiskTemp=null;}
    result["storage_temp"]=savedDiskTemp;result["cpu_fan"]=savedFan;result["board_temp"]=savedBoard;
    result["status"]=result["cpu_temp"]!=null?"LibreHardwareMonitor .NET 10":"LHM sensor unavailable";
    PublishShared(result);Output(result);if(provider)Status(result["cpu_temp"]!=null||result["cpu_power"]!=null||result["cpu_mhz"]!=null?"ready":"no_sensors");
    if(stream)Thread.Sleep(800);
  }while(stream);
 }finally{c.Close();}
}catch(Exception e){Output(Result("LHM "+e.GetType().Name));Fail("lhm_error",7);}finally{ClearShared();if(owns){try{arbiter!.ReleaseMutex();}catch{}}arbiter?.Dispose();stopEvent?.Dispose();}

internal static class Native{
 [DllImport("advapi32.dll", SetLastError=true)]internal static extern bool OpenProcessToken(IntPtr process,uint desiredAccess,out IntPtr token);
 [DllImport("kernel32.dll")]internal static extern bool CloseHandle(IntPtr handle);
}
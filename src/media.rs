use nanoserde::{DeJson, SerJson};
use std::os::windows::process::CommandExt;
use std::process::Command;
#[derive(Clone, Debug, Default, SerJson, DeJson)]
#[nserde(default)]
pub struct Session {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub status: String,
    pub current: bool,
    pub previous: bool,
    pub next: bool,
    pub toggle: bool,
}
const API: &str = r#"
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask=[System.WindowsRuntimeSystemExtensions].GetMethods()|Where-Object {$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'}|Select-Object -First 1
function Wait-WinRt($operation,[Type]$resultType){$task=$asTask.MakeGenericMethod($resultType).Invoke($null,@($operation));$task.Wait(2000)|Out-Null;if($task.IsCompleted){return $task.Result}}
$managerType=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
$m=Wait-WinRt ($managerType::RequestAsync()) $managerType
"#;
fn run(script: &str, source: Option<&str>) -> Option<String> {
    let path = std::env::var("WINDIR").ok()?;
    let mut c = Command::new(
        std::path::Path::new(&path).join("System32/WindowsPowerShell/v1.0/powershell.exe"),
    );
    c.creation_flags(0x08000000).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &format!("{API}\n{script}"),
    ]);
    if let Some(v) = source {
        c.env("VMONIK_MEDIA_SOURCE", v);
    }
    let out = c.output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}
pub fn sessions() -> Vec<Session> {
    let code = r#"
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
$items=@()
if($null -ne $m){
 $current=$m.GetCurrentSession()
 $propType=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties,Windows.Media.Control,ContentType=WindowsRuntime]
 foreach($s in @($m.GetSessions())|Select-Object -First 8){
  try{$p=Wait-WinRt ($s.TryGetMediaPropertiesAsync()) $propType;$info=$s.GetPlaybackInfo();$ctl=$info.Controls
  $items+= [pscustomobject]@{source=[string]$s.SourceAppUserModelId;title=[string]$p.Title;artist=[string]$p.Artist;status=[string]$info.PlaybackStatus;current=($null -ne $current -and $current.SourceAppUserModelId -eq $s.SourceAppUserModelId);previous=[bool]$ctl.IsPreviousEnabled;next=[bool]$ctl.IsNextEnabled;toggle=[bool]$ctl.IsPlayPauseToggleEnabled}}
  catch{}
 }
}
ConvertTo-Json -InputObject @($items) -Compress
"#;
    run(code, None)
        .and_then(|s| Vec::<Session>::deserialize_json(&s).ok())
        .unwrap_or_default()
}
pub fn selected<'a>(all: &'a [Session], source: &str) -> Option<&'a Session> {
    all.iter()
        .find(|s| !source.is_empty() && s.source == source)
        .or_else(|| all.iter().find(|s| s.current))
        .or_else(|| all.first())
}
pub fn action(source: String, action: u8) {
    let method = match action {
        0 => "TrySkipPreviousAsync",
        1 => "TryTogglePlayPauseAsync",
        2 => "TrySkipNextAsync",
        _ => return,
    };
    std::thread::spawn(move || {
        let script = format!(
            r#"
if($null -eq $m){{exit}}
$s=@($m.GetSessions())|Where-Object {{$_.SourceAppUserModelId -eq $env:VMONIK_MEDIA_SOURCE}}|Select-Object -First 1
if($null -eq $s){{exit}}
Wait-WinRt ($s.{method}()) ([bool]) | Out-Null
"#
        );
        let _ = run(&script, Some(&source));
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_handles_empty_and_fallback() {
        assert!(selected(&[], "").is_none());
        let a = Session {
            source: "a".into(),
            ..Default::default()
        };
        let b = Session {
            source: "b".into(),
            current: true,
            ..Default::default()
        };
        assert_eq!(selected(&[a.clone(), b.clone()], "").unwrap().source, "b");
        assert_eq!(selected(&[a, b], "a").unwrap().source, "a");
    }
}

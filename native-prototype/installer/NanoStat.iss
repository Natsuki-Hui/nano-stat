; NanoStat Inno Setup 安装脚本
; 通过 scripts/build-installer.ps1 调用，所有路径由命令行 /D 参数注入，不在仓库中硬编码本机路径。

#ifndef MyAppName
  #define MyAppName "NanoStat"
#endif
#ifndef MyAppVersion
  #define MyAppVersion "1.5.22"
#endif
#ifndef MyAppRevision
  #define MyAppRevision "r170"
#endif
#ifndef MyAppExeName
  #define MyAppExeName "nanostat-native-prototype.exe"
#endif
#ifndef SourceRoot
  #define SourceRoot ".."
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif
#ifndef OutputBaseName
  #define OutputBaseName "NanoStat-Setup-" + MyAppVersion
#endif
#ifndef PayloadDir
  #error PayloadDir must be supplied by build-installer.ps1
#endif

[Setup]
AppId={{1A09431A-66FA-47FD-800B-B9639FE441A1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion} ({#MyAppRevision})
AppPublisher=NanoStat
DefaultDirName={localappdata}\NanoStatNative
DefaultGroupName=NanoStat
DisableProgramGroupPage=yes
DisableDirPage=yes
UsePreviousAppDir=no
PrivilegesRequired=admin
CloseApplications=no
RestartApplications=no
LicenseFile={#SourceRoot}\..\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseName}
SetupIconFile={#SourceRoot}\assets\app.ico
UninstallDisplayIcon={app}\app.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName=NanoStat
VersionInfoDescription=NanoStat Setup
VersionInfoProductTextVersion={#MyAppVersion}-{#MyAppRevision}

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

; vcruntime140.dll 由 build-installer.ps1 先复制到暂存载荷根目录，
; 避免 32 位 ISCC 进程访问 System32 时被 WOW64 重定向到 SysWOW64 而打入 x86 版本。
[Files]
Source: "{#PayloadDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#SourceRoot}\assets\app.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\NanoStat"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app.ico"; Comment: "NanoStat"
Name: "{userdesktop}\NanoStat"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\app.ico"; Comment: "NanoStat"

[InstallDelete]
Type: files; Name: "{userprograms}\NanoStat（Rust+Slint重构版）.lnk"
Type: files; Name: "{userdesktop}\NanoStat（Rust+Slint重构版）.lnk"
Type: files; Name: "{commondesktop}\NanoStat（Rust+Slint重构版）.lnk"
Type: files; Name: "{commonprograms}\NanoStat（Rust+Slint重构版）.lnk"
Type: files; Name: "{app}\nanostat-native.exe"
Type: files; Name: "{userdesktop}\NanoStat.lnk"
Type: files; Name: "{userdesktop}\NanoStat（原生版）.lnk"
Type: files; Name: "{userdesktop}\NanoStat（原生迁移版）.lnk"
Type: files; Name: "{userprograms}\NanoStat.lnk"
Type: files; Name: "{userprograms}\NanoStat（原生版）.lnk"
Type: files; Name: "{userprograms}\NanoStat（原生迁移版）.lnk"

[Code]
function ExtractUninstaller(const UninstallString: String): String;
var
  S: String;
begin
  S := Trim(UninstallString);
  if (Length(S) > 1) and (S[1] = '"') then begin
    Delete(S, 1, 1);
    if Pos('"', S) > 0 then
      Result := Copy(S, 1, Pos('"', S) - 1)
    else
      Result := S;
  end else
    Result := S;
end;

procedure StopNanoStatProcesses();
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM nanostat-native-prototype.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM nanostat-native.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM lhm-bridge.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM PresentMon-2.6.0-x64.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(300);
end;

function HasPawnIO(): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(HKLM64, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO', 'DisplayVersion', Version)
    and (Trim(Version) <> '');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    // 静默安装（winget / 无人值守）不得弹出阻塞式消息框。
    if (not WizardSilent()) and (not HasPawnIO()) then
      MsgBox('未检测到 PawnIO 驱动。' + #13#10#13#10 +
        'NanoStat 需要安装 PawnIO 才能正常读取 CPU 温度和封装功耗。' + #13#10 +
        '请先安装 PawnIO（https://pawnio.eu/），安装完成后再启动 NanoStat。',
        mbInformation, MB_OK);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  UninstallString: String;
  Uninstaller: String;
  ResultCode: Integer;
begin
  StopNanoStatProcesses();
  if not RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{1A09431A-66FA-47FD-800B-B9639FE441A1}_is1', 'UninstallString', UninstallString) then
    RegQueryStringValue(HKLM, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{1A09431A-66FA-47FD-800B-B9639FE441A1}_is1', 'UninstallString', UninstallString);
  if UninstallString <> '' then begin
    Uninstaller := ExtractUninstaller(UninstallString);
    if FileExists(Uninstaller) then begin
      Exec(Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      if ResultCode <> 0 then begin
        Result := '卸载旧版本失败（错误码 ' + IntToStr(ResultCode) + '），安装已取消。';
        Exit;
      end;
      Sleep(800);
    end;
  end;
  Result := '';
end;
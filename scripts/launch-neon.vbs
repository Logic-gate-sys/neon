Option Explicit

Dim shell, fso, root, env, executable, python
Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
Set env = shell.Environment("Process")

root = fso.GetParentFolderName(WScript.ScriptFullName)
executable = fso.BuildPath(root, "neon.exe")
python = shell.ExpandEnvironmentStrings("%LOCALAPPDATA%")

If Not fso.FileExists(executable) Then
    MsgBox "Neon could not be found. Extract the complete Windows package first.", vbCritical, "Neon"
    WScript.Quit 1
End If

' Keep the native GUI launch separate from the developer PowerShell console.
' The Rust executable is built with the Windows GUI subsystem, so no terminal
' window is created for normal use.
env("NEON_PYTHON") = "python"
env("NEON_AI_PACKAGE_DIR") = fso.BuildPath(root, "python")

shell.CurrentDirectory = root
shell.Run """" & executable & """", 0, False

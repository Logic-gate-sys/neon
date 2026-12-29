Option Explicit

Dim shell, fso, root, env, executable
Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
Set env = shell.Environment("Process")

root = fso.GetParentFolderName(WScript.ScriptFullName)
executable = fso.BuildPath(root, "neon.exe")

If Not fso.FileExists(executable) Then
    MsgBox "Neon could not be found. Extract the complete Windows package first.", vbCritical, "Neon"
    WScript.Quit 1
End If

env("NEON_PYTHON") = "python"
env("NEON_AI_PACKAGE_DIR") = fso.BuildPath(root, "python")

' Launch the native GUI subsystem without opening a terminal window.
shell.Run """" & executable & """", 0, False

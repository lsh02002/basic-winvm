Import "winforms.bas"

Print "=== FORM TEST ==="

Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "My First Form"
MainForm.Width = 800
MainForm.Height = 600

Print MainForm.Title
Print MainForm.Width
Print MainForm.Height
Print MainForm.IsOpen()

Call MainForm.Show()

Print MainForm.IsOpen()

Call MainForm.Run()

Print MainForm.IsOpen()
Print "Application finished"

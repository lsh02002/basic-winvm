Import "winforms.bas"

Dim FirstForm As WinForms.Form = New WinForms.Form()

FirstForm.Title = "First Form"
FirstForm.Width = 640
FirstForm.Height = 480

Dim SecondForm As WinForms.Form = New WinForms.Form()

SecondForm.Title = "Second Form"
SecondForm.Width = 800
SecondForm.Height = 600

Call FirstForm.Show()
Call FirstForm.Run()

Call SecondForm.Show()
Call SecondForm.Run()

Print "All forms closed"
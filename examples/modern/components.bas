Import "winforms.bas"

Print "=== COMPONENT TEST ==="

Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "basic-winvm - Components Test"
MainForm.Width = 680
MainForm.Height = 500

Call MainForm.Show()

' Label
Call MainForm.AddControl("Label", 1, "User Name", 20, 20, 200, 25)

' TextBox
Call MainForm.AddControl("TextBox", 2, "Master", 20, 50, 300, 30)

' Button
Call MainForm.AddControl("Button", 3, "Confirm", 340, 50, 120, 30)

' CheckBox
Call MainForm.AddControl("CheckBox", 4, "Save Settings", 20, 100, 250, 30)

' ComboBox
Call MainForm.AddControl("ComboBox", 5, "", 20, 150, 440, 180)

' ListBox
Call MainForm.AddControl("ListBox", 6, "", 20, 210, 440, 180)

' ComboBox Items
GuiAddItem(5, "Windows")
GuiAddItem(5, "Linux")
GuiAddItem(5, "macOS")

GuiSelectItem(5, 0)

' ListBox Items
GuiAddItem(6, "BASIC")
GuiAddItem(6, "Rust")
GuiAddItem(6, "C++")

GuiSelectItem(6, 1)

' Change Text
GuiSetText(2, "Hello BASIC")

' CheckBox
GuiSetChecked(4, True)

Print GuiGetText(2)
Print GuiIsChecked(4)
Print GuiSelectedIndex(5)
Print GuiSelectedIndex(6)

Call MainForm.Run()

Print "Window closed"

Import "winforms.bas"

Sub OpenFileClick()

    Dim path As String = GuiOpenFileDialog("Open File", "*.*")

    If path <> "" Then
        Print path
        GuiSetText(1, path)
    End If

End Sub


Sub SaveFileClick()

    Dim path As String = GuiSaveFileDialog("Save File", "*.csv")

    If path <> "" Then
        Print path
        GuiSetText(1, path)
    End If

End Sub


Sub GridChanged()

    Dim rowIndex As Integer = GuiGridSelectedRow(10)

    If rowIndex >= 0 Then
        Print GuiGridGetCell(10, rowIndex, 0)
        Print GuiGridGetCell(10, rowIndex, 1)
    End If

End Sub


Sub TreeChanged()

    Print "Selected Node:"
    Print GuiTreeSelectedNode(20)

End Sub


Sub TabChanged()

    Print "Selected Tab:"
    Print GuiTabSelectedIndex(30)

End Sub


Dim MainForm As WinForms.Form = New WinForms.Form()

MainForm.Title = "Advanced GUI Test"
MainForm.Width = 900
MainForm.Height = 550

Call MainForm.Show()

' Status Label

Call MainForm.AddControl("Label", 1, "Ready", 20, 20, 800, 25)

' File Dialog Buttons

Call MainForm.AddControl("Button", 2, "Open File", 20, 55, 120, 30)

Call MainForm.AddControl("Button", 3, "Save File", 150, 55, 120, 30)

' TreeView

Call MainForm.AddControl("TreeView", 20, "", 20, 110, 200, 350)

GuiTreeAddNode(20, 1, 0, "Products")

GuiTreeAddNode(20, 2, 1, "Electronics")

GuiTreeAddNode(20, 3, 1, "Accessories")

GuiTreeAddNode(20, 4, 2, "Keyboard")

GuiTreeAddNode(20, 5, 2, "Monitor")

' TabControl

Call MainForm.AddControl("TabControl", 30, "", 240, 110, 600, 350)

GuiTabAdd(30, "Inventory")

GuiTabAdd(30, "Settings")

' DataGrid

Call MainForm.AddControl("DataGrid", 10, "", 260, 150, 560, 290)

GuiGridAddColumn(10, "Code", 100)

GuiGridAddColumn(10, "Product", 220)

GuiGridAddColumn(10, "Quantity", 100)

GuiGridAddRow(10, "P001")

GuiGridSetCell(10, 0, 1, "Keyboard")
GuiGridSetCell(10, 0, 2, "120")

GuiGridAddRow(10, "P002")

GuiGridSetCell(10, 1, 1, "Mouse")
GuiGridSetCell(10, 1, 2, "85")

GuiGridAddRow(10, "P003")

GuiGridSetCell(10, 2, 1, "Monitor")
GuiGridSetCell(10, 2, 2, "24")

' Attach DataGrid to Inventory tab

GuiTabAttach(30, 0, 10)

' Settings page

Call MainForm.AddControl("Label", 31, "Application Settings", 270, 160, 250, 30)

Call MainForm.AddControl("CheckBox", 32, "Enable notifications", 270, 210, 250, 30)

GuiTabAttach(30, 1, 31)

GuiTabAttach(30, 1, 32)

GuiTabSelect(30, 0)

' Event Handlers

GuiAddHandler(2, "Click", AddressOf OpenFileClick)

GuiAddHandler(3, "Click", AddressOf SaveFileClick)

GuiAddHandler(10, "SelectionChanged", AddressOf GridChanged)

GuiAddHandler(20, "SelectionChanged", AddressOf TreeChanged)

GuiAddHandler(30, "SelectionChanged", AddressOf TabChanged)

Print "=== ADVANCED GUI TEST ==="

Print GuiGridRowCount(10)

Print GuiGridGetCell(10, 0, 1)

Call MainForm.Run()

Print "Application finished"

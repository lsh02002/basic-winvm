Sub ScrollChanged()
    GuiSetText(5, "Scroll: " + Str$(GuiScrollGet(4)))
End Sub

Sub AddDynamic()
    If Not GuiControlExists(20) Then
        GuiAddChild(1, "Label", 20, "Dynamic item", 10, 125, 150, 25)
    End If
End Sub

Sub RemoveDynamic()
    If GuiControlExists(20) Then
        GuiRemoveControl(20)
    End If
End Sub

Sub FormatText()
    GuiEditSelect(3, 0, -1)
    GuiRichFormat(3, "Consolas", 14, 255, True, False, False)
End Sub

Sub CopyText()
    GuiEditSelect(3, 0, -1)
    GuiEditAction(3, "Copy")
End Sub

Sub PasteText()
    GuiEditAction(3, "Paste")
End Sub

Sub DeleteGroup()
    If GuiControlExists(2) Then
        GuiRemoveControl(2)
        GuiSetText(5, "Group removed")
    End If
End Sub

GuiWindowOpen(1, "Container and editor test", 800, 500)

' 왼쪽 Panel
GuiAddControl("Panel", 1, "", 0, 0, 270, 360)
GuiControlDock(1, "Left")

' GroupBox
GuiAddChild(1, "GroupBox", 2, "Nested controls", 10, 10, 240, 105)

GuiAddChild(2, "HScrollBar", 4, "", 10, 25, 215, 20)
GuiAddChild(2, "Button", 6, "Add dynamic", 10, 55, 100, 30)
GuiAddChild(2, "Button", 7, "Remove", 115, 55, 100, 30)

GuiAddChild(1, "Label", 5, "Scroll: 0", 10, 165, 235, 25)
GuiAddChild(1, "Button", 8, "Format", 10, 205, 100, 30)
GuiAddChild(1, "Button", 9, "Copy", 115, 205, 100, 30)
GuiAddChild(1, "Button", 10, "Paste", 10, 245, 100, 30)
GuiAddChild(1, "Button", 11, "Delete group", 115, 245, 120, 30)

' 오른쪽 RichTextBox
GuiAddControl("RichTextBox", 3, "Hello Basic-WinVM!", 280, 5, 400, 300)
GuiControlDock(3, "Fill")
GuiRichBackColor(3, 16777215)

' ScrollBar 설정
GuiScrollRange(4, 0, 100)
GuiScrollSet(4, 0)

' 이벤트
GuiAddHandler(4, "ValueChanged", AddressOf ScrollChanged)
GuiAddHandler(6, "Click", AddressOf AddDynamic)
GuiAddHandler(7, "Click", AddressOf RemoveDynamic)
GuiAddHandler(8, "Click", AddressOf FormatText)
GuiAddHandler(9, "Click", AddressOf CopyText)
GuiAddHandler(10, "Click", AddressOf PasteText)
GuiAddHandler(11, "Click", AddressOf DeleteGroup)

Print GuiControlParent(4)
Print GuiControlExists(4)

GuiRun()

Const surfaceX As Integer = 16
Const surfaceY As Integer = 40
Const formW As Integer = 540
Const formH As Integer = 420

Dim itemKind(63) As String
Dim itemText(63) As String

Dim itemX(63) As Integer
Dim itemY(63) As Integer
Dim itemW(63) As Integer
Dim itemH(63) As Integer

Dim itemId(63) As Integer

Dim itemCount As Integer = 0
Dim nextId As Integer = 1

Dim picked As Integer = -1
Dim dragMode As Integer = 0

Dim startX As Integer
Dim startY As Integer

Dim baseX As Integer
Dim baseY As Integer
Dim baseW As Integer
Dim baseH As Integer

Function ClampNum(n As Integer, lo As Integer, hi As Integer) As Integer
    If n < lo Then
        Return lo
    End If

    If n > hi Then
        Return hi
    End If

    Return n
End Function

Function SnapNum(n As Integer) As Integer
    If GuiIsChecked(12) Then
        Return Int((n + 5) / 10) * 10
    End If

    Return n
End Function

Function NumText(n As Integer) As String
    Return Mid$(Str$(n), 2)
End Function

Function ReadUnsigned(s As String) As Integer
    If Len(s) = 0 Or Len(s) > 4 Then
        Throw "Enter a number from 0 to 9999"
    End If

    Dim j As Integer = 1

    While j <= Len(s)
        If Instr("0123456789", Mid$(s, j, 1)) = 0 Then
            Throw "Only digits are allowed"
        End If

        j = j + 1
    Wend

    Return Val(s)
End Function

Function ToolKind(n As Integer) As String
    If n = 1 Then
        Return "Button"
    End If

    If n = 2 Then
        Return "Label"
    End If

    If n = 3 Then
        Return "TextBox"
    End If

    If n = 4 Then
        Return "CheckBox"
    End If

    If n = 5 Then
        Return "ComboBox"
    End If

    If n = 6 Then
        Return "ListBox"
    End If

    If n = 7 Then
        Return "GroupBox"
    End If

    Return ""
End Function

Sub ShowProperties()
    If picked < 0 Then
        GuiSetText(21, "No selection")

        GuiSetText(23, "")
        GuiSetText(25, "")
        GuiSetText(27, "")
        GuiSetText(29, "")
        GuiSetText(31, "")

        Return
    End If

    GuiSetText(21, itemKind(picked) + " #" + NumText(itemId(picked)))

    GuiSetText(23, itemText(picked))
    GuiSetText(25, NumText(itemX(picked)))
    GuiSetText(27, NumText(itemY(picked)))
    GuiSetText(29, NumText(itemW(picked)))
    GuiSetText(31, NumText(itemH(picked)))
End Sub

Sub RenderItem(idx As Integer)
    Dim x As Integer = surfaceX + itemX(idx)
    Dim y As Integer = surfaceY + itemY(idx)

    Dim w As Integer = itemW(idx)
    Dim h As Integer = itemH(idx)

    Dim k As String = itemKind(idx)

    If k = "Label" Then
        GuiCanvasText(5, x + 3, y + 4, itemText(idx), 0)
    Else
        Dim shade As Double = 16777215

        If k = "Button" Then
            shade = 15132390
        End If

        GuiCanvasRect(5, x, y, w, h, shade, True)
        GuiCanvasRect(5, x, y, w, h, 8421504, False)

        If k = "CheckBox" Then
            GuiCanvasRect(5, x + 4, y + 4, 13, 13, 4210752, False)
            GuiCanvasText(5, x + 23, y + 3, itemText(idx), 0)
        Else
            GuiCanvasText(5, x + 5, y + 4, itemText(idx), 0)
        End If

        If k = "ComboBox" Then
            GuiCanvasText(5, x + w - 16, y + 4, "v", 0)
        End If
    End If
End Sub

Sub RenderDesigner()
    GuiCanvasClear(5, 15790320)

    GuiCanvasText(5, surfaceX, 12, "Form preview - 540 x 420", 0)

    GuiCanvasRect(5, surfaceX, surfaceY, formW, formH, 16777215, True)

    If GuiIsChecked(12) Then
        Dim gx As Integer = 20

        While gx < formW
            GuiCanvasLine(5, surfaceX + gx, surfaceY, surfaceX + gx, surfaceY + formH, 15132390, 1)

            gx = gx + 20
        Wend

        Dim gy As Integer = 20

        While gy < formH
            GuiCanvasLine(5, surfaceX, surfaceY + gy, surfaceX + formW, surfaceY + gy, 15132390, 1)

            gy = gy + 20
        Wend
    End If

    GuiCanvasRect(5, surfaceX, surfaceY, formW, formH, 8421504, False)

    Dim idx As Integer = 0

    While idx < itemCount
        Call RenderItem(idx)

        idx = idx + 1
    Wend

    ' 선택 테두리 및 Resize Handle
    If picked >= 0 Then
        Dim sx As Integer = surfaceX + itemX(picked)

        Dim sy As Integer = surfaceY + itemY(picked)

        Dim sw As Integer = itemW(picked)

        Dim sh As Integer = itemH(picked)

        GuiCanvasRect(5, sx - 2, sy - 2, sw + 4, sh + 4, 255, False)

        GuiCanvasRect(5, sx + sw - 4, sy + sh - 4, 8, 8, 255, True)
    End If
End Sub

Function HitItem(px As Integer, py As Integer) As Integer
    Dim idx As Integer = itemCount - 1

    While idx >= 0
        If px >= itemX(idx) And px <= itemX(idx) + itemW(idx) Then
            If py >= itemY(idx) And py <= itemY(idx) + itemH(idx) Then
                Return idx
            End If
        End If

        idx = idx - 1
    Wend

    Return -1
End Function

Sub CreateItem(k As String, px As Integer, py As Integer)
    If itemCount >= 64 Then
        GuiSetText(17, "Maximum 64 controls")
        Return
    End If

    picked = itemCount

    itemCount = itemCount + 1

    itemKind(picked) = k
    itemText(picked) = k

    itemId(picked) = nextId
    nextId = nextId + 1

    itemW(picked) = 120
    itemH(picked) = 30

    If k = "TextBox" Or k = "ComboBox" Or k = "ListBox" Then
        itemText(picked) = ""
    End If

    If k = "ListBox" Or k = "GroupBox" Then
        itemH(picked) = 90
    End If

    itemX(picked) = ClampNum(SnapNum(px), 0, formW - itemW(picked))

    itemY(picked) = ClampNum(SnapNum(py), 0, formH - itemH(picked))

    GuiSelectItem(11, 0)

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerDown()
    If GuiEventButton() <> 1 Then
        Return
    End If

    dragMode = 0

    Dim px As Integer = GuiEventX() - surfaceX
    Dim py As Integer = GuiEventY() - surfaceY

    Dim k As String = ToolKind(GuiSelectedIndex(11))

    ' Toolbox에서 Control을 선택한 경우
    If k <> "" Then
        If px >= 0 And px < formW And py >= 0 And py < formH Then
            Call CreateItem(k, px, py)
        End If

        Return
    End If

    ' Resize Handle 검사
    If picked >= 0 Then
        If Abs(px - itemX(picked) - itemW(picked)) <= 6 And Abs(py - itemY(picked) - itemH(picked)) <= 6 Then
            dragMode = 2
        End If
    End If

    ' 일반 Control 선택 및 이동
    If dragMode <> 2 Then
        picked = HitItem(px, py)

        If picked >= 0 Then
            dragMode = 1
        End If
    End If

    If picked >= 0 Then
        startX = px
        startY = py

        baseX = itemX(picked)
        baseY = itemY(picked)

        baseW = itemW(picked)
        baseH = itemH(picked)
    End If

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DragTo(px As Integer, py As Integer)
    If picked < 0 Or dragMode = 0 Then
        Return
    End If

    If dragMode = 1 Then
        itemX(picked) = ClampNum(SnapNum(baseX + px - startX), 0, formW - itemW(picked))

        itemY(picked) = ClampNum(SnapNum(baseY + py - startY), 0, formH - itemH(picked))
    Else
        itemW(picked) = ClampNum(SnapNum(baseW + px - startX), 30, formW - itemX(picked))

        itemH(picked) = ClampNum(SnapNum(baseH + py - startY), 24, formH - itemY(picked))
    End If

    Call RenderDesigner()
End Sub

Sub DesignerMove()
    If dragMode = 0 Then
        Return
    End If

    If GuiEventButtons() = 1 Then
        Call DragTo(GuiEventX() - surfaceX, GuiEventY() - surfaceY)
    Else
        dragMode = 0

        Call ShowProperties()
    End If
End Sub

Sub DesignerUp()
    If GuiEventButton() = 1 And dragMode <> 0 Then
        Call DragTo(GuiEventX() - surfaceX, GuiEventY() - surfaceY)

        dragMode = 0

        Call ShowProperties()
    End If
End Sub

Sub ApplyProperties()
    If picked < 0 Then
        Return
    End If

    Try
        Dim nx As Integer = ReadUnsigned(GuiGetText(25))
        Dim ny As Integer = ReadUnsigned(GuiGetText(27))

        Dim nw As Integer = ReadUnsigned(GuiGetText(29))
        Dim nh As Integer = ReadUnsigned(GuiGetText(31))

        Dim caption As String = GuiGetText(23)

        If nw < 30 Or nh < 24 Or nx + nw > formW Or ny + nh > formH Then
            Throw "Control bounds outside form"
        End If

        If Len(caption) > 100 Then
            Throw "Text is too long"
        End If

        itemX(picked) = nx
        itemY(picked) = ny
        itemW(picked) = nw
        itemH(picked) = nh

        itemText(picked) = caption

        GuiSetText(17, "Properties applied")

        Call ShowProperties()
        Call RenderDesigner()

    Catch problem As String
        Dim answer As Integer = GuiMessageBox("Invalid properties", problem, "OK")
    End Try
End Sub

Sub DeleteItem()
    If picked < 0 Then
        Return
    End If

    Dim idx As Integer = picked

    While idx < itemCount - 1
        itemKind(idx) = itemKind(idx + 1)
        itemText(idx) = itemText(idx + 1)

        itemX(idx) = itemX(idx + 1)
        itemY(idx) = itemY(idx + 1)

        itemW(idx) = itemW(idx + 1)
        itemH(idx) = itemH(idx + 1)

        itemId(idx) = itemId(idx + 1)

        idx = idx + 1
    Wend

    itemCount = itemCount - 1

    picked = -1
    dragMode = 0

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DuplicateItem()
    If picked < 0 Or itemCount >= 64 Then
        Return
    End If

    Dim src As Integer = picked
    Dim dst As Integer = itemCount

    itemKind(dst) = itemKind(src)
    itemText(dst) = itemText(src)

    itemW(dst) = itemW(src)
    itemH(dst) = itemH(src)

    itemX(dst) = ClampNum(itemX(src) + 10, 0, formW - itemW(dst))

    itemY(dst) = ClampNum(itemY(src) + 10, 0, formH - itemH(dst))

    itemId(dst) = nextId

    nextId = nextId + 1

    itemCount = itemCount + 1

    picked = dst

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerKey()
    ' Delete
    If GuiEventKey() = 46 Then
        Call DeleteItem()
    End If

    ' Escape
    If GuiEventKey() = 27 Then
        picked = -1
        dragMode = 0

        Call ShowProperties()
        Call RenderDesigner()
    End If
End Sub

Sub GridChanged()
    Call RenderDesigner()
End Sub

Sub PreviewForm()
    If GuiWindowIsOpen(2) Then
        Return
    End If

    GuiWindowOpen(2, "Generated Form", 580, 480)

    Dim idx As Integer = 0

    While idx < itemCount
        GuiAddControl(itemKind(idx), itemId(idx), itemText(idx), itemX(idx), itemY(idx), itemW(idx), itemH(idx))

        If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
            If itemText(idx) <> "" Then
                GuiAddItem(itemId(idx), itemText(idx))
                GuiSelectItem(itemId(idx), 0)
            End If
        End If

        idx = idx + 1
    Wend

    GuiWindowModal(2, 1)
End Sub

Function SourceText(s As String) As String
    Dim q As String = Chr$(34)

    Dim resultText As String = q

    Dim idx As Integer = 1

    While idx <= Len(s)
        Dim ch As String = Mid$(s, idx, 1)

        If ch = q Then
            resultText = resultText + q + " + Chr$(34) + " + q
        Else
            If ch = Chr$(13) Then
                resultText = resultText + q + " + Chr$(13) + " + q
            Else
                If ch = Chr$(10) Then
                    resultText = resultText + q + " + Chr$(10) + " + q
                Else
                    resultText = resultText + ch
                End If
            End If
        End If

        idx = idx + 1
    Wend

    Return resultText + q
End Function

Function ControlSource(idx As Integer) As String
    Dim codeLine As String = "GuiAddControl(" + SourceText(itemKind(idx))

    codeLine = codeLine + ", " + NumText(itemId(idx))

    codeLine = codeLine + ", " + SourceText(itemText(idx))

    codeLine = codeLine + ", " + NumText(itemX(idx))

    codeLine = codeLine + ", " + NumText(itemY(idx))

    codeLine = codeLine + ", " + NumText(itemW(idx))

    codeLine = codeLine + ", " + NumText(itemH(idx)) + ")"

    Return codeLine
End Function

Sub ExportForm()
    Dim filePath As String = GuiSaveFileDialog("Export BASIC source (.bas)", "*.bas")

    If filePath = "" Then
        Return
    End If

    Dim opened As Boolean = False

    Try
        Open filePath For Output As #1

        opened = True

        Print #1, "GuiWindowOpen(1, " + SourceText("Generated Form") + ", 580, 480)"

        Dim idx As Integer = 0

        While idx < itemCount
            Print #1, ControlSource(idx)

            If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
                If itemText(idx) <> "" Then
                    Print #1, "GuiAddItem(" + NumText(itemId(idx)) + ", " + SourceText(itemText(idx)) + ")"

                    Print #1, "GuiSelectItem(" + NumText(itemId(idx)) + ", 0)"
                End If
            End If

            idx = idx + 1
        Wend

        Print #1, "GuiRun()"

        Close #1

        opened = False

        GuiSetText(17, "Export completed")

        Print "Exported: "; filePath

    Catch problem As String
        If opened Then
            Close #1
        End If

        Dim answer As Integer = GuiMessageBox("Export failed", problem, "OK")
    End Try
End Sub

GuiWindowOpen(1, "Basic-WinVM Form Studio", 1180, 720)

' === Left Toolbox Panel ===

GuiAddControl("Panel", 1, "", 0, 0, 175, 600)
GuiControlDock(1, "Left")

GuiAddControl("Splitter", 2, "", 175, 0, 7, 600)
GuiControlDock(2, "Left")
GuiSplitterBind(2, 1, 160, 260)

' === Right Property Panel ===

GuiAddControl("Panel", 3, "", 960, 0, 220, 600)
GuiControlDock(3, "Right")

GuiAddControl("Splitter", 4, "", 953, 0, 7, 600)
GuiControlDock(4, "Right")
GuiSplitterBind(4, 3, 205, 300)

' === Central Design Canvas ===

GuiAddControl("Canvas", 5, "", 182, 0, 760, 600)
GuiControlDock(5, "Fill")

' === Toolbox ===

GuiAddChild(1, "Label", 10, "Toolbox", 10, 10, 145, 24)

GuiAddChild(1, "ListBox", 11, "", 10, 40, 145, 170)

GuiAddItem(11, "Select")
GuiAddItem(11, "Button")
GuiAddItem(11, "Label")
GuiAddItem(11, "TextBox")
GuiAddItem(11, "CheckBox")
GuiAddItem(11, "ComboBox")
GuiAddItem(11, "ListBox")
GuiAddItem(11, "GroupBox")

GuiSelectItem(11, 0)

GuiAddChild(1, "CheckBox", 12, "Snap to grid", 10, 220, 145, 25)

GuiSetChecked(12, True)

GuiAddChild(1, "Button", 13, "Preview", 10, 260, 145, 34)

GuiAddChild(1, "Button", 14, "Export BASIC", 10, 300, 145, 34)

GuiAddChild(1, "Button", 15, "Duplicate", 10, 340, 145, 34)

GuiAddChild(1, "Button", 16, "Delete", 10, 380, 145, 34)

GuiAddChild(1, "Label", 17, "Choose a tool, then click the form.", 10, 430, 145, 60)

' === Properties ===

GuiAddChild(3, "Label", 20, "Properties", 10, 10, 190, 24)

GuiAddChild(3, "Label", 21, "No selection", 10, 40, 190, 26)

GuiAddChild(3, "Label", 22, "Text", 10, 80, 190, 20)
GuiAddChild(3, "TextBox", 23, "", 10, 105, 190, 26)

GuiAddChild(3, "Label", 24, "X", 10, 145, 55, 20)
GuiAddChild(3, "TextBox", 25, "", 65, 142, 125, 26)

GuiAddChild(3, "Label", 26, "Y", 10, 180, 55, 20)
GuiAddChild(3, "TextBox", 27, "", 65, 177, 125, 26)

GuiAddChild(3, "Label", 28, "Width", 10, 215, 55, 20)
GuiAddChild(3, "TextBox", 29, "", 65, 212, 125, 26)

GuiAddChild(3, "Label", 30, "Height", 10, 250, 55, 20)
GuiAddChild(3, "TextBox", 31, "", 65, 247, 125, 26)

GuiAddChild(3, "Button", 32, "Apply properties", 10, 290, 190, 35)

' === Font ===

GuiControlFont(10, "Segoe UI", 12, True, False, False)

GuiControlFont(20, "Segoe UI", 12, True, False, False)

GuiControlFont(5, "Segoe UI", 10, False, False, False)

' === Mouse / Keyboard Events ===

GuiAddHandler(5, "MouseDown", AddressOf DesignerDown)

GuiAddHandler(5, "MouseMove", AddressOf DesignerMove)

GuiAddHandler(5, "MouseUp", AddressOf DesignerUp)

GuiAddHandler(5, "KeyDown", AddressOf DesignerKey)

' === Button Events ===

GuiAddHandler(12, "CheckedChanged", AddressOf GridChanged)

GuiAddHandler(13, "Click", AddressOf PreviewForm)

GuiAddHandler(14, "Click", AddressOf ExportForm)

GuiAddHandler(15, "Click", AddressOf DuplicateItem)

GuiAddHandler(16, "Click", AddressOf DeleteItem)

GuiAddHandler(32, "Click", AddressOf ApplyProperties)

' === Start Designer ===

Call RenderDesigner()

GuiRun()


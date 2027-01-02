' Basic-WinVM Visual Form Designer v0.9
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
Dim itemAction(63) As String

Dim history As List = New List()
Dim historyPos As Integer = -1

Dim stageKind(63) As String
Dim stageText(63) As String
Dim stageAction(63) As String
Dim stageX(63) As Integer
Dim stageY(63) As Integer
Dim stageW(63) As Integer
Dim stageH(63) As Integer
Dim stageId(63) As Integer

Dim decodeText As String
Dim decodePos As Integer

Dim docPath(15) As String
Dim docText(15) As String
Dim docSaved(15) As String
Dim docCount As Integer = 0
Dim docActive As Integer = -1
Dim projectEntry As String = ""
Dim projectFiles As List = New List()
Dim diagnostics As List = New List()
Dim intelSources As List = New List()
Dim intelRows As List = New List()
Dim intelMode As Integer = 0
Dim debugBreaks As List = New List()
Dim debugSnapshot As List = New List()
Dim buildAssets As List = New List()
Dim debugActive As Boolean = False
Dim debugState As String = "Idle"
Dim componentPath As String = ""
Dim componentRows As List = New List()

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
    If n = 8 Then
        Return "RadioButton"
    End If
    If n = 9 Then
        Return "ProgressBar"
    End If
    If n = 10 Then
        Return "Panel"
    End If
    If n = 11 Then
        Return "DataGrid"
    End If
    If n = 12 Then
        Return "TreeView"
    End If
    If n = 13 Then
        Return "TabControl"
    End If
    If n = 14 Then
        Return "MultiLineTextBox"
    End If
    If n = 15 Then
        Return "PasswordBox"
    End If
    If n = 16 Then
        Return "RichTextBox"
    End If
    If n = 17 Then
        Return "HScrollBar"
    End If
    If n = 18 Then
        Return "VScrollBar"
    End If
    If n = 19 Then
        Return "DatePicker"
    End If
    If n = 20 Then
        Return "ImageBox"
    End If
    If n = 21 Then
        Return "Canvas"
    End If
    If n = 22 Then
        Return "CodeEditor"
    End If
    If n = 23 Then
        Return "ToolBar"
    End If
    If n = 24 Then
        Return "StatusBar"
    End If
    Return ""
End Function

Function SupportedDesignerKind(k As String) As Boolean
    Dim idx As Integer = 1
    While idx <= 24
        If ToolKind(idx) = k Then
            Return True
        End If
        idx = idx + 1
    Wend
    Return False
End Function

Sub ShowProperties()
    If picked < 0 Then
        GuiSetText(21, "No selection")
        GuiSetText(23, "")
        GuiSetText(25, "")
        GuiSetText(27, "")
        GuiSetText(29, "")
        GuiSetText(31, "")
        GuiSetText(34, "")
        GuiControlSetEnabled(34, False)
        Return
    End If

    GuiSetText(21, itemKind(picked) + " #" + NumText(itemId(picked)))
    GuiSetText(23, itemText(picked))
    GuiSetText(25, NumText(itemX(picked)))
    GuiSetText(27, NumText(itemY(picked)))
    GuiSetText(29, NumText(itemW(picked)))
    GuiSetText(31, NumText(itemH(picked)))
    GuiSetText(34, itemAction(picked))
    GuiControlSetEnabled(34, itemKind(picked) = "Button")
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
    If itemCount >= 64 Or nextId >= 32767 Then
        GuiSetText(17, "Maximum 64 controls")
        Return
    End If

    picked = itemCount
    itemCount = itemCount + 1

    itemKind(picked) = k
    itemText(picked) = k
    itemAction(picked) = ""
    itemId(picked) = nextId
    nextId = nextId + 1

    itemW(picked) = 120
    itemH(picked) = 30

    If k = "TextBox" Or k = "ComboBox" Or k = "ListBox" Or k = "MultiLineTextBox" Or k = "PasswordBox" Or k = "RichTextBox" Or k = "CodeEditor" Then
        itemText(picked) = ""
    End If
    If k = "ListBox" Or k = "GroupBox" Or k = "Panel" Or k = "TreeView" Or k = "DataGrid" Or k = "TabControl" Or k = "MultiLineTextBox" Or k = "RichTextBox" Or k = "ImageBox" Or k = "Canvas" Or k = "CodeEditor" Then
        itemW(picked) = 180
        itemH(picked) = 90
    End If
    If k = "TabControl" Then
        itemText(picked) = "Page 1"
    End If
    If k = "DataGrid" Then
        itemText(picked) = "Column 1"
    End If
    If k = "VScrollBar" Then
        itemW(picked) = 30
        itemH(picked) = 100
    End If

    itemX(picked) = ClampNum(SnapNum(px), 0, formW - itemW(picked))
    itemY(picked) = ClampNum(SnapNum(py), 0, formH - itemH(picked))

    GuiSelectItem(11, 0)
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerDown()
    If GuiEventButton() <> 1 Then
        Return
    End If

    Call FinishDrag()

    Dim px As Integer = GuiEventX() - surfaceX
    Dim py As Integer = GuiEventY() - surfaceY
    Dim k As String = ToolKind(GuiSelectedIndex(11))

    If k <> "" Then
        If px >= 0 And px < formW And py >= 0 And py < formH Then
            Call CreateItem(k, px, py)
        End If
        Return
    End If

    If picked >= 0 Then
        If Abs(px - itemX(picked) - itemW(picked)) <= 6 And Abs(py - itemY(picked) - itemH(picked)) <= 6 Then
            dragMode = 2
        End If
    End If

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
        Call FinishDrag()
        Call ShowProperties()
    End If
End Sub

Sub DesignerUp()
    If GuiEventButton() = 1 And dragMode <> 0 Then
        Call DragTo(GuiEventX() - surfaceX, GuiEventY() - surfaceY)
        Call FinishDrag()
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
        Dim messageText As String = ""
        If itemKind(picked) = "Button" Then
            messageText = GuiGetText(34)
        End If
        Call CheckProjectText(caption)
        Call CheckProjectText(messageText)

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
        itemAction(picked) = messageText
        Call RecordHistory()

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
        itemAction(idx) = itemAction(idx + 1)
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
    Call RecordHistory()

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DuplicateItem()
    If picked < 0 Or itemCount >= 64 Or nextId >= 32767 Then
        Return
    End If

    Dim src As Integer = picked
    Dim dst As Integer = itemCount

    itemKind(dst) = itemKind(src)
    itemText(dst) = itemText(src)
    itemAction(dst) = itemAction(src)
    itemW(dst) = itemW(src)
    itemH(dst) = itemH(src)
    itemX(dst) = ClampNum(itemX(src) + 10, 0, formW - itemW(dst))
    itemY(dst) = ClampNum(itemY(src) + 10, 0, formH - itemH(dst))
    itemId(dst) = nextId

    nextId = nextId + 1
    itemCount = itemCount + 1
    picked = dst
    Call RecordHistory()

    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub DesignerKey()
    If GuiEventKey() = 46 Then
        Call DeleteItem()
    End If
    If GuiEventKey() = 27 Then
        Call FinishDrag()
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
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            GuiAddHandler(itemId(idx), "Click", AddressOf PreviewButtonClick)
        End If
        If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
            If itemText(idx) <> "" Then
                GuiAddItem(itemId(idx), itemText(idx))
                GuiSelectItem(itemId(idx), 0)
            End If
        End If
        If itemKind(idx) = "DataGrid" And itemText(idx) <> "" Then
            GuiGridAddColumn(itemId(idx), itemText(idx), itemW(idx))
        End If
        If itemKind(idx) = "TabControl" And itemText(idx) <> "" Then
            GuiTabAdd(itemId(idx), itemText(idx))
            GuiTabSelect(itemId(idx), 0)
        End If
        idx = idx + 1
    Wend

    GuiWindowModal(2, 1)
End Sub

' Convert arbitrary text into a valid BASIC expression.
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

Function ControlSetupSource(idx As Integer) As String
    Dim nl As String = Chr$(13) + Chr$(10)
    Dim codeText As String = ""
    Dim controlIdText As String = NumText(itemId(idx))
    If itemText(idx) <> "" Then
        If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Then
            codeText = codeText + "GuiAddItem(" + controlIdText + ", " + SourceText(itemText(idx)) + ")" + nl
            codeText = codeText + "GuiSelectItem(" + controlIdText + ", 0)" + nl
        End If
        If itemKind(idx) = "DataGrid" Then
            codeText = codeText + "GuiGridAddColumn(" + controlIdText + ", " + SourceText(itemText(idx)) + ", " + NumText(itemW(idx)) + ")" + nl
        End If
        If itemKind(idx) = "TabControl" Then
            codeText = codeText + "GuiTabAdd(" + controlIdText + ", " + SourceText(itemText(idx)) + ")" + nl
            codeText = codeText + "GuiTabSelect(" + controlIdText + ", 0)" + nl
        End If
    End If
    Return codeText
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

        Call ExportHandlers()
        Print #1, "GuiWindowOpen(1, " + SourceText("Generated Form") + ", 580, 480)"

        Dim idx As Integer = 0
        While idx < itemCount
            Print #1, ControlSource(idx)
            If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
                Print #1, "GuiAddHandler(" + NumText(itemId(idx)) + ", " + SourceText("Click") + ", AddressOf Click" + NumText(itemId(idx)) + ")"
            End If
            Dim setupText As String = ControlSetupSource(idx)
            If setupText <> "" Then
                Print #1, setupText;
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

' Project file and history helpers
Sub CheckProjectText(s As String)
    If Len(s) > 100 Then
        Throw "Text is too long"
    End If
    If Instr(s, Chr$(0)) > 0 Or Instr(s, Chr$(10)) > 0 Or Instr(s, Chr$(13)) > 0 Then
        Throw "Project text must be a single line"
    End If
End Sub

Function PackField(s As String) As String
    Return NumText(Len(s)) + ":" + s
End Function

Function SnapshotText() As String
    Dim resultText As String = PackField(NumText(itemCount))
    resultText = resultText + PackField(NumText(nextId))
    resultText = resultText + PackField(NumText(picked + 1))
    Dim idx As Integer = 0
    While idx < itemCount
        resultText = resultText + PackField(itemKind(idx))
        resultText = resultText + PackField(itemText(idx))
        resultText = resultText + PackField(itemAction(idx))
        resultText = resultText + PackField(NumText(itemId(idx)))
        resultText = resultText + PackField(NumText(itemX(idx)))
        resultText = resultText + PackField(NumText(itemY(idx)))
        resultText = resultText + PackField(NumText(itemW(idx)))
        resultText = resultText + PackField(NumText(itemH(idx)))
        idx = idx + 1
    Wend
    Return resultText
End Function

Function ReadPacked() As String
    Dim sep As Integer = Instr(decodePos, decodeText, ":")
    If sep <= decodePos Or sep - decodePos > 3 Then
        Throw "Invalid project field"
    End If
    Dim countChars As Integer = ReadUnsigned(Mid$(decodeText, decodePos, sep - decodePos))
    If countChars > 100 Or sep + countChars > Len(decodeText) Then
        Throw "Truncated project field"
    End If
    decodePos = sep + countChars + 1
    Return Mid$(decodeText, sep + 1, countChars)
End Function

Function ReadProjectNum(lo As Integer, hi As Integer) As Integer
    Dim s As String = ReadPacked()
    If Len(s) = 0 Or Len(s) > 5 Then
        Throw "Invalid project number"
    End If
    Dim j As Integer = 1
    While j <= Len(s)
        If Instr("0123456789", Mid$(s, j, 1)) = 0 Then
            Throw "Invalid project number"
        End If
        j = j + 1
    Wend
    Dim valueNum As Double = Val(s)
    If valueNum < lo Or valueNum > hi Then
        Throw "Project number out of range"
    End If
    Return valueNum
End Function

Sub RestoreSnapshot(snapshot As String)
    If Len(snapshot) > 24000 Then
        Throw "Project too large"
    End If
    decodeText = snapshot
    decodePos = 1
    Dim newCount As Integer = ReadProjectNum(0, 64)
    Dim newNext As Integer = ReadProjectNum(1, 32767)
    Dim newPicked As Integer = ReadProjectNum(0, newCount) - 1
    Dim idx As Integer = 0
    While idx < newCount
        stageKind(idx) = ReadPacked()
        stageText(idx) = ReadPacked()
        stageAction(idx) = ReadPacked()
        If Not SupportedDesignerKind(stageKind(idx)) Then
            Throw "Unsupported control kind"
        End If
        Call CheckProjectText(stageText(idx))
        Call CheckProjectText(stageAction(idx))
        If stageKind(idx) <> "Button" And stageAction(idx) <> "" Then
            Throw "Only buttons support click messages"
        End If
        stageId(idx) = ReadProjectNum(1, newNext - 1)
        stageX(idx) = ReadProjectNum(0, formW - 30)
        stageY(idx) = ReadProjectNum(0, formH - 24)
        stageW(idx) = ReadProjectNum(30, formW - stageX(idx))
        stageH(idx) = ReadProjectNum(24, formH - stageY(idx))
        Dim j As Integer = 0
        While j < idx
            If stageId(j) = stageId(idx) Then
                Throw "Duplicate control ID"
            End If
            j = j + 1
        Wend
        idx = idx + 1
    Wend
    If decodePos <> Len(decodeText) + 1 Then
        Throw "Unexpected project data"
    End If

    ' Replace current data only after complete validation.
    idx = 0
    While idx < newCount
        itemKind(idx) = stageKind(idx)
        itemText(idx) = stageText(idx)
        itemAction(idx) = stageAction(idx)
        itemId(idx) = stageId(idx)
        itemX(idx) = stageX(idx)
        itemY(idx) = stageY(idx)
        itemW(idx) = stageW(idx)
        itemH(idx) = stageH(idx)
        idx = idx + 1
    Wend
    itemCount = newCount
    nextId = newNext
    picked = newPicked
    dragMode = 0
End Sub

Sub UpdateHistoryButtons()
    GuiControlSetEnabled(40, historyPos > 0)
    GuiControlSetEnabled(41, historyPos + 1 < history.Count())
End Sub

Sub RecordHistory()
    While history.Count() > historyPos + 1
        Call history.Remove(history.Count() - 1)
    Wend
    Call history.Add(SnapshotText())
    If history.Count() > 16 Then
        Call history.Remove(0)
    End If
    historyPos = history.Count() - 1
    Call UpdateHistoryButtons()
End Sub

Sub FinishDrag()
    If dragMode <> 0 Then
        dragMode = 0
        If picked >= 0 Then
            If itemX(picked) <> baseX Or itemY(picked) <> baseY Or itemW(picked) <> baseW Or itemH(picked) <> baseH Then
                Call RecordHistory()
            End If
        End If
    End If
End Sub

Sub UndoEdit()
    Call FinishDrag()
    If historyPos <= 0 Then
        Return
    End If
    Dim snapshot As String = history.Get(historyPos - 1)
    Call RestoreSnapshot(snapshot)
    historyPos = historyPos - 1
    Call UpdateHistoryButtons()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "Undo")
End Sub

Sub RedoEdit()
    If historyPos + 1 >= history.Count() Then
        Return
    End If
    Dim snapshot As String = history.Get(historyPos + 1)
    Call RestoreSnapshot(snapshot)
    historyPos = historyPos + 1
    Call UpdateHistoryButtons()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "Redo")
End Sub

Sub SaveProject()
    Dim pathText As String = GuiSaveFileDialog("Save Form Project (.bwf)", "*.bwf")
    If pathText = "" Then
        Return
    End If
    Dim opened As Boolean = False
    Try
        Dim snapshot As String = SnapshotText()
        Open pathText For Output As #2
        opened = True
        Print #2, "BWF1"
        Print #2, snapshot
        Close #2
        opened = False
        GuiSetText(17, "Project saved")
    Catch problem As String
        If opened Then
            Close #2
        End If
        Dim answer As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub LoadProject()
    Dim pathText As String = GuiOpenFileDialog("Open Form Project", "*.bwf")
    If pathText = "" Then
        Return
    End If
    Dim opened As Boolean = False
    Try
        Open pathText For Input As #2
        opened = True
        If LOF(2) > 100000 Then
            Throw "Project file too large"
        End If
        Dim headerText As String
        Dim snapshot As String
        Line Input #2, headerText
        If headerText <> "BWF1" Then
            Throw "Invalid project format"
        End If
        Line Input #2, snapshot
        If EOF(2) = 0 Then
            Throw "Unexpected extra project data"
        End If
        Close #2
        opened = False
        Call RestoreSnapshot(snapshot)
        Call RecordHistory()
        Call ShowProperties()
        Call RenderDesigner()
        GuiSetText(17, "Project loaded")
    Catch problem As String
        If opened Then
            Close #2
        End If
        Dim answer As Integer = GuiMessageBox("Load failed", problem, "OK")
    End Try
End Sub

Sub NewProject()
    Dim answer As Integer = GuiMessageBox("New form", "Clear current form?", "YESNO")
    If answer <> 6 Then
        Return
    End If
    itemCount = 0
    nextId = 1
    picked = -1
    dragMode = 0
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
    GuiSetText(17, "New form")
End Sub

Sub AlignItem()
    If picked < 0 Then
        Return
    End If
    Dim mode As Integer = GuiSelectedIndex(36)
    If mode = 0 Then
        itemX(picked) = 0
    End If
    If mode = 1 Then
        itemX(picked) = formW - itemW(picked)
    End If
    If mode = 2 Then
        itemY(picked) = 0
    End If
    If mode = 3 Then
        itemY(picked) = formH - itemH(picked)
    End If
    If mode = 4 Then
        itemX(picked) = Int((formW - itemW(picked)) / 2)
    End If
    If mode = 5 Then
        itemY(picked) = Int((formH - itemH(picked)) / 2)
    End If
    Call RecordHistory()
    Call ShowProperties()
    Call RenderDesigner()
End Sub

Sub PreviewButtonClick()
    Dim clickedId As Integer = GuiEventControl()
    Dim idx As Integer = 0
    While idx < itemCount
        If itemId(idx) = clickedId And itemKind(idx) = "Button" Then
            If itemAction(idx) <> "" Then
                Dim answer As Integer = GuiMessageBox("Button", itemAction(idx), "OK")
            End If
            Return
        End If
        idx = idx + 1
    Wend
End Sub

Sub ExportHandlers()
    Dim idx As Integer = 0
    While idx < itemCount
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            Print #1, "Sub Click" + NumText(itemId(idx)) + "()"
            Print #1, "    Dim answer As Integer = GuiMessageBox(" + SourceText("Button") + ", " + SourceText(itemAction(idx)) + ", " + SourceText("OK") + ")"
            Print #1, "End Sub"
            Print #1,
        End If
        idx = idx + 1
    Wend
End Sub

Function BuildSource() As String
    Dim nl As String = Chr$(13) + Chr$(10)
    Dim codeText As String = ""
    Dim idx As Integer = 0
    While idx < itemCount
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            codeText = codeText + "Sub Click" + NumText(itemId(idx)) + "()" + nl
            codeText = codeText + "    Dim answer As Integer = GuiMessageBox(" + SourceText("Button") + ", " + SourceText(itemAction(idx)) + ", " + SourceText("OK") + ")" + nl
            codeText = codeText + "End Sub" + nl + nl
        End If
        idx = idx + 1
    Wend

    codeText = codeText + "GuiWindowOpen(1, " + SourceText("Generated Form") + ", 580, 480)" + nl
    idx = 0
    While idx < itemCount
        codeText = codeText + ControlSource(idx) + nl
        If itemKind(idx) = "Button" And itemAction(idx) <> "" Then
            codeText = codeText + "GuiAddHandler(" + NumText(itemId(idx)) + ", " + SourceText("Click") + ", AddressOf Click" + NumText(itemId(idx)) + ")" + nl
        End If
        codeText = codeText + ControlSetupSource(idx)
        idx = idx + 1
    Wend
    Return codeText + "GuiRun()" + nl
End Function

' Code Studio v0.9: one editor, multiple document buffers.
Sub EditorCapture()
    If docActive >= 0 Then
        docText(docActive) = GuiGetText(3)
    End If
End Sub

Function EditorLabel(idx As Integer) As String
    Dim labelText As String = "Untitled " + NumText(idx + 1)
    If docPath(idx) <> "" Then
        labelText = StudioPathName(docPath(idx))
    End If
    If docText(idx) <> docSaved(idx) Then
        labelText = "*" + labelText
    End If
    Return labelText
End Function

Sub EditorTitle()
    Dim titleText As String = EditorLabel(docActive)
    If docPath(docActive) <> "" Then
        titleText = docPath(docActive)
    End If
    If projectEntry <> "" Then
        titleText = titleText + " | Entry: " + StudioPathName(projectEntry)
    End If
    GuiWindowSetTitle(3, "Code Studio v0.9 - " + titleText)
End Sub

Sub EditorTabs()
    GuiTabReset(5)
    Dim idx As Integer = 0
    While idx < docCount
        GuiTabAdd(5, EditorLabel(idx))
        idx = idx + 1
    Wend
    GuiTabSelect(5, docActive)
    Call EditorTitle()
End Sub

Sub EditorStatus()
    Dim total As Double = GuiEditorLineCount(3)
    GuiSetText(4, GuiEditorPosition(3) + " | Lines: " + Str$(total))
End Sub

Sub EditorClearDiagnostics()
    If diagnostics.Count() > 0 Then
        Call diagnostics.Clear()
        GuiGridClear(40)
    End If
End Sub

Sub EditorChanged()
    Call EditorClearDiagnostics()
    Call EditorStatus()
    Call EditorIntelAuto()
End Sub

Sub EditorGoLine()
    Try
        Dim lineNo As Double = Val(GuiGetText(37))
        GuiEditorGotoLine(3, lineNo)
        Call EditorStatus()
        Call EditorIntelAuto()
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorColor()
    Try
        GuiBasicHighlight(3)
        Call EditorStatus()
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorLoad()
    Dim wasClean As Boolean = docText(docActive) = docSaved(docActive)
    GuiSetText(3, docText(docActive))
    docText(docActive) = GuiGetText(3)
    If wasClean Then
        docSaved(docActive) = docText(docActive)
    End If
    Call EditorTabs()
    Call EditorStatus()
    Call EditorIntelClear()
End Sub

Sub EditorSelect(idx As Integer)
    If idx < 0 Or idx >= docCount Then
        Return
    End If
    If idx = docActive Then
        GuiTabSelect(5, idx)
        Return
    End If
    Call EditorCapture()
    docActive = idx
    Call EditorLoad()
End Sub

Sub EditorTabChanged()
    Call EditorSelect(GuiTabSelectedIndex(5))
End Sub

Sub EditorAppend(pathText As String, textValue As String, savedValue As String)
    If docCount >= 16 Then
        Throw "Maximum of 16 open documents"
    End If
    docPath(docCount) = pathText
    docText(docCount) = textValue
    docSaved(docCount) = savedValue
    docCount = docCount + 1
    Call EditorSelect(docCount - 1)
End Sub

Function EditorFindDocument(pathText As String) As Integer
    Dim idx As Integer = 0
    While idx < docCount
        If docPath(idx) = pathText Then
            Return idx
        End If
        idx = idx + 1
    Wend
    Return -1
End Function

Sub EditorOpenPath(pathText As String)
    Dim canonical As String = StudioPath(pathText)
    Dim idx As Integer = EditorFindDocument(canonical)
    If idx >= 0 Then
        Call EditorSelect(idx)
        Return
    End If
    Dim sourceValue As String = StudioReadSource(canonical)
    Call EditorAppend(canonical, sourceValue, sourceValue)
End Sub

Sub EditorNew()
    Try
        Call EditorAppend("", "", "")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("New failed", problem, "OK")
    End Try
End Sub

Sub EditorGenerate()
    Try
        Call EditorAppend("", BuildSource(), "")
        Call EditorColor()
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Generate failed", problem, "OK")
    End Try
End Sub

Sub EditorOpenFile()
    Try
        Dim pathText As String = GuiOpenFileDialog("Open BASIC source", "*.bas")
        If pathText <> "" Then
            Call EditorOpenPath(pathText)
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Open failed", problem, "OK")
    End Try
End Sub

Function EditorSaveIndex(idx As Integer, saveAs As Boolean) As Boolean
    Dim pathText As String = docPath(idx)
    If pathText = "" Or saveAs Then
        pathText = GuiSaveFileDialog("Save BASIC source (.bas)", "*.bas")
        If pathText = "" Then
            Return False
        End If
    End If
    pathText = StudioPath(pathText)
    Dim other As Integer = EditorFindDocument(pathText)
    If other >= 0 And other <> idx Then
        Throw "This file is already open in another tab"
    End If
    StudioWriteSource(pathText, docText(idx))
    docPath(idx) = StudioPath(pathText)
    docSaved(idx) = docText(idx)
    Return True
End Function

Sub EditorSave()
    If debugActive Then
        GuiSetText(91, "Stop debugging before saving source")
        Return
    End If
    Try
        Call EditorCapture()
        If EditorSaveIndex(docActive, False) Then
            Call EditorTabs()
            GuiSetText(4, "Saved")
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub EditorSaveAs()
    If debugActive Then
        GuiSetText(91, "Stop debugging before saving source")
        Return
    End If
    Try
        Call EditorCapture()
        If EditorSaveIndex(docActive, True) Then
            Call EditorTabs()
            GuiSetText(4, "Saved")
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Save failed", problem, "OK")
    End Try
End Sub

Sub EditorSaveAll()
    If debugActive Then
        GuiSetText(91, "Stop debugging before saving source")
        Return
    End If
    Try
        Call EditorCapture()
        Dim idx As Integer = 0
        While idx < docCount
            If docText(idx) <> docSaved(idx) Then
                If Not EditorSaveIndex(idx, False) Then
                    Call EditorTabs()
                    GuiSetText(4, "Save All cancelled")
                    Return
                End If
            End If
            idx = idx + 1
        Wend
        Call EditorTabs()
        GuiSetText(4, "All modified documents saved")
    Catch problem As String
        Call EditorTabs()
        Dim reply As Integer = GuiMessageBox("Save All failed", problem, "OK")
    End Try
End Sub

Sub EditorSetProject(pathText As String)
    Dim entry As String = StudioPath(pathText)
    StudioProjectFiles(entry, projectFiles)
    Call EditorClearDiagnostics()
    projectEntry = entry
    GuiListReset(7)
    Dim idx As Integer = 0
    While idx < projectFiles.Count()
        Dim relativeName As String = projectFiles.Get(idx)
        GuiAddItem(7, relativeName)
        idx = idx + 2
    Wend
    GuiSetText(9, "Entry: " + StudioPathName(projectEntry))
    Call EditorTitle()
End Sub

Sub EditorOpenProject()
    Try
        Dim pathText As String = GuiOpenFileDialog("Select project entry BASIC file", "*.bas")
        If pathText = "" Then
            Return
        End If
        Call EditorSetProject(pathText)
        Call EditorOpenPath(projectEntry)
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Project failed", problem, "OK")
    End Try
End Sub

Sub EditorRefreshProject()
    If projectEntry = "" Then
        Return
    End If
    Try
        Call EditorSetProject(projectEntry)
        GuiSetText(4, "Project refreshed")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Refresh failed", problem, "OK")
    End Try
End Sub

Sub EditorProjectSelection()
    Try
        Dim idx As Integer = GuiSelectedIndex(7)
        If idx >= 0 And idx * 2 + 1 < projectFiles.Count() Then
            Dim pathText As String = projectFiles.Get(idx * 2 + 1)
            Call EditorOpenPath(pathText)
        End If
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Open failed", problem, "OK")
    End Try
End Sub

Sub EditorSetEntry()
    Try
        If docPath(docActive) = "" Then
            Throw "Save the entry file first"
        End If
        Call EditorSetProject(docPath(docActive))
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Entry failed", problem, "OK")
    End Try
End Sub

Function EditorBuildPath() As String
    Call EditorCapture()
    Dim idx As Integer = 0
    While idx < docCount
        If docSaved(idx) <> docText(idx) Then
            Throw "Save All modified tabs before Check or Run"
        End If
        idx = idx + 1
    Wend
    If projectEntry <> "" Then
        Return projectEntry
    End If
    If docPath(docActive) = "" Then
        Throw "Save the active source file first"
    End If
    Return docPath(docActive)
End Function

Function EditorValidate(pathText As String) As Boolean
    Call diagnostics.Clear()
    GuiGridClear(40)
    Dim valid As Boolean = StudioCheckDiagnostics(pathText, diagnostics)

    If valid Then
        GuiSetText(4, "Compile OK: " + StudioPathName(pathText))
        Return True
    End If

    Dim idx As Integer = 0
    Dim rowIdx As Integer = 0

    While idx + 3 < diagnostics.Count()
        Dim severity As String = diagnostics.Get(idx)
        Dim filePath As String = diagnostics.Get(idx + 1)
        Dim lineNo As Double = diagnostics.Get(idx + 2)
        Dim detail As String = diagnostics.Get(idx + 3)
        Dim displayFile As String = "(unknown)"
        If filePath <> "" Then
            displayFile = Left$(filePath, 255)
        End If
        Dim lineText As String = "-"
        If lineNo > 0 Then
            lineText = Str$(lineNo)
        End If
        GuiGridAddRow(40, severity)
        GuiGridSetCell(40, rowIdx, 1, displayFile)
        GuiGridSetCell(40, rowIdx, 2, lineText)
        GuiGridSetCell(40, rowIdx, 3, detail)
        rowIdx = rowIdx + 1
        idx = idx + 4
    Wend

    GuiSetText(4, "Compile failed - select an error to open its source")
    Return False
End Function

Sub EditorCheck()
    Try
        Dim pathText As String = EditorBuildPath()
        Dim valid As Boolean = EditorValidate(pathText)
    Catch problem As String
        GuiSetText(4, problem)
        Dim reply As Integer = GuiMessageBox("Check failed", problem, "OK")
    End Try
End Sub

Sub EditorJumpError()
    Try
        Dim selected As Integer = GuiGridSelectedRow(40)
        If selected < 0 Then
            Return
        End If
        Dim idx As Integer = selected * 4
        If idx + 3 >= diagnostics.Count() Then
            Return
        End If
        Dim filePath As String = diagnostics.Get(idx + 1)
        Dim lineNo As Double = diagnostics.Get(idx + 2)
        Dim detail As String = diagnostics.Get(idx + 3)
        If filePath = "" Or lineNo <= 0 Then
            GuiSetText(4, detail)
            Return
        End If
        Call EditorOpenPath(filePath)
        If GuiGetText(3) <> docSaved(docActive) Then
            GuiSetText(4, "Save and Check again before jumping")
            Return
        End If
        GuiEditorGotoLine(3, lineNo)
        Call EditorIntelAuto()
        GuiSetText(4, "Error: " + detail)
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorRun()
    Try
        If debugActive Then
            Throw "Stop debugging before normal Run"
        End If
        Dim pathText As String = EditorBuildPath()
        If Not EditorValidate(pathText) Then
            Return
        End If
        Dim pid As Double = StudioRunFile(pathText)
        GuiSetText(4, "Started " + StudioPathName(pathText) + " | PID " + Str$(pid))
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Run failed", problem, "OK")
    End Try
End Sub

Sub EditorFindNext()
    Try
        Dim found As Boolean = GuiEditorFind(3, GuiGetText(30))
        If found Then
            Call EditorIntelClear()
            GuiSetText(4, "Found | " + GuiEditorPosition(3))
        Else
            GuiSetText(4, "Not found")
        End If
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorReplace()
    Dim reply As Integer = GuiMessageBox("Replace All", "Replace all matches in the active tab?", "YESNO")
    If reply <> 6 Then
        Return
    End If
    Try
        Dim amount As Double = GuiEditorReplaceAll(3, GuiGetText(30), GuiGetText(31))
        Call EditorClearDiagnostics()
        Call EditorIntelClear()
        Call EditorCapture()
        Call EditorTabs()
        GuiSetText(4, "Replaced: " + Str$(amount))
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorIndent()
    Try
        GuiEditorIndent(3)
        Call EditorClearDiagnostics()
        Call EditorIntelClear()
        Call EditorCapture()
        Call EditorTabs()
        GuiSetText(4, "Source indented")
    Catch problem As String
        GuiSetText(4, problem)
    End Try
End Sub

Sub EditorCloseTab()
    Call EditorCapture()
    Dim idx As Integer = docActive
    If docText(idx) <> docSaved(idx) Then
        Dim reply As Integer = GuiMessageBox("Unsaved source", "Discard changes in this tab?", "YESNO")
        If reply <> 6 Then
            Return
        End If
    End If
    While idx + 1 < docCount
        docPath(idx) = docPath(idx + 1)
        docText(idx) = docText(idx + 1)
        docSaved(idx) = docSaved(idx + 1)
        idx = idx + 1
    Wend
    docCount = docCount - 1
    docPath(docCount) = ""
    docText(docCount) = ""
    docSaved(docCount) = ""
    If docCount = 0 Then
        docActive = -1
        Call EditorAppend("", "", "")
    Else
        If docActive >= docCount Then
            docActive = docCount - 1
        End If
        Call EditorLoad()
    End If
End Sub

Sub EditorClose()
    Call EditorCapture()
    Dim idx As Integer = 0
    Dim hasChanges As Boolean = False
    While idx < docCount
        If docText(idx) <> docSaved(idx) Then
            hasChanges = True
        End If
        idx = idx + 1
    Wend
    If hasChanges Then
        Dim reply As Integer = GuiMessageBox("Unsaved source", "Discard changes in all modified tabs?", "YESNO")
        If reply <> 6 Then
            Return
        End If
    End If
    Call EditorDebugStop()
    GuiWindowEndModal(3, 1)
End Sub

' IntelliSense: suggestions and declaration outline share the right-hand grid.
Sub EditorIntelClear()
    Call intelRows.Clear()
    GuiGridClear(61)
    GuiSetText(67, "Type a prefix or click Suggest")
End Sub

Sub EditorIntelRender()
    GuiGridClear(61)
    Dim idx As Integer = 0
    Dim rowIdx As Integer = 0
    While idx + 3 < intelRows.Count()
        Dim nameText As String = intelRows.Get(idx)
        Dim kindText As String = intelRows.Get(idx + 1)
        If intelMode = 1 Then
            Dim declLine As Double = intelRows.Get(idx + 3)
            kindText = kindText + " | " + Str$(declLine)
        End If
        GuiGridAddRow(61, nameText)
        GuiGridSetCell(61, rowIdx, 1, kindText)
        idx = idx + 4
        rowIdx = rowIdx + 1
    Wend
End Sub

Sub EditorIntelRefresh(showAll As Boolean)
    Try
        intelMode = 0
        Call intelSources.Clear()
        Dim idx As Integer = 0
        While idx < docCount
            If idx <> docActive Then
                Call intelSources.Add(docText(idx))
            End If
            idx = idx + 1
        Wend
        Dim hint As String = GuiEditorSuggest(3, intelSources, intelRows, showAll)
        Call EditorIntelRender()
        If hint <> "" Then
            GuiSetText(67, hint)
        Else
            If intelRows.Count() = 0 Then
                GuiSetText(67, "No suggestions")
            Else
                GuiSetText(67, Str$(intelRows.Count() / 4) + " suggestions. Select and Insert.")
            End If
        End If
    Catch problem As String
        Call EditorIntelClear()
        GuiSetText(67, problem)
    End Try
End Sub

Sub EditorIntelSuggest()
    Call EditorIntelRefresh(True)
End Sub

Sub EditorIntelAuto()
    If GuiIsChecked(66) Then
        Call EditorIntelRefresh(False)
    Else
        Call EditorIntelClear()
    End If
End Sub

Sub EditorIntelOutline()
    Try
        intelMode = 1
        GuiEditorOutline(3, intelRows)
        Call EditorIntelRender()
        GuiSetText(67, "Select a declaration and click Insert / Go")
    Catch problem As String
        GuiSetText(67, problem)
    End Try
End Sub

Sub EditorIntelPick()
    Dim rowIdx As Integer = GuiGridSelectedRow(61)
    If rowIdx < 0 Then
        Return
    End If
    Dim idx As Integer = rowIdx * 4
    If idx + 3 < intelRows.Count() Then
        Dim detail As String = intelRows.Get(idx + 2)
        GuiSetText(67, detail)
    End If
End Sub

Sub EditorIntelApply()
    Try
        Dim rowIdx As Integer = GuiGridSelectedRow(61)
        If rowIdx < 0 Then
            GuiSetText(67, "Select a suggestion or declaration first")
            Return
        End If
        Dim idx As Integer = rowIdx * 4
        If idx + 3 >= intelRows.Count() Then
            Return
        End If
        If intelMode = 1 Then
            Dim declLine As Double = intelRows.Get(idx + 3)
            GuiEditorGotoLine(3, declLine)
            Call EditorStatus()
        Else
            Dim nameText As String = intelRows.Get(idx)
            Dim stampText As String = intelRows.Get(idx + 3)
            GuiEditorComplete(3, nameText, stampText)
            Call EditorCapture()
            Call EditorClearDiagnostics()
            Call EditorTabs()
            Call EditorStatus()
            Call EditorIntelAuto()
        End If
    Catch problem As String
        Call EditorIntelClear()
        GuiSetText(67, problem)
    End Try
End Sub

Sub EditorKeyUp()
    Call EditorStatus()
    Dim keyCode As Double = GuiEventKey()
    If keyCode >= 33 And keyCode <= 40 Then
        Call EditorIntelAuto()
    End If
End Sub

Sub EditorMouseUp()
    Call EditorStatus()
    Call EditorIntelAuto()
End Sub

' Source-level debugger: breakpoint pairs and paused snapshots.
Sub EditorDebugBreakpoints()
    GuiGridClear(80)
    Dim idx As Integer = 0
    Dim rowIdx As Integer = 0
    While idx + 1 < debugBreaks.Count()
        Dim filePath As String = debugBreaks.Get(idx)
        Dim lineNo As Double = debugBreaks.Get(idx + 1)
        GuiGridAddRow(80, "Breakpoint")
        GuiGridSetCell(80, rowIdx, 1, StudioPathName(filePath))
        GuiGridSetCell(80, rowIdx, 2, Str$(lineNo) + " | " + filePath)
        idx = idx + 2
        rowIdx = rowIdx + 1
    Wend
    GuiSetText(91, Str$(debugBreaks.Count() / 2) + " breakpoints for next debug run")
End Sub

Sub EditorDebugToggle()
    Try
        If debugActive Then
            Throw "Stop debugging before changing breakpoints"
        End If
        Call EditorCapture()
        If docActive < 0 Then
            Return
        End If
        If docPath(docActive) = "" Or docText(docActive) <> docSaved(docActive) Then
            Throw "Save the source file before setting a breakpoint"
        End If
        Dim filePath As String = StudioPath(docPath(docActive))
        Dim lineNo As Double = GuiEditorCurrentLine(3)
        Dim idx As Integer = 0
        While idx + 1 < debugBreaks.Count()
            Dim existingFile As String = debugBreaks.Get(idx)
            Dim existingLine As Double = debugBreaks.Get(idx + 1)
            If existingFile = filePath And existingLine = lineNo Then
                Call debugBreaks.Remove(idx + 1)
                Call debugBreaks.Remove(idx)
                Call EditorDebugBreakpoints()
                Return
            End If
            idx = idx + 2
        Wend
        If debugBreaks.Count() >= 512 Then
            Throw "Maximum 256 breakpoints"
        End If
        Call debugBreaks.Add(filePath)
        Call debugBreaks.Add(lineNo)
        Call EditorDebugBreakpoints()
    Catch problem As String
        GuiSetText(91, problem)
    End Try
End Sub

Sub EditorDebugClear()
    If debugActive Then
        GuiSetText(91, "Stop debugging before clearing breakpoints")
        Return
    End If
    Call debugBreaks.Clear()
    Call EditorDebugBreakpoints()
End Sub

Sub EditorDebugRender()
    GuiGridClear(80)
    If debugSnapshot.Count() < 4 Then
        Return
    End If
    Dim wanted As String = GuiGetText(92)
    Dim idx As Integer = 4
    Dim rowIdx As Integer = 0
    Dim matches As Integer = 0
    While idx + 2 < debugSnapshot.Count()
        Dim kindText As String = debugSnapshot.Get(idx)
        Dim nameText As String = debugSnapshot.Get(idx + 1)
        Dim valueText As String = debugSnapshot.Get(idx + 2)
        Dim showRow As Boolean = True
        If wanted <> "" And kindText <> "Stack" Then
            showRow = (nameText = wanted)
            If showRow Then
                kindText = "Watch: " + kindText
                matches = matches + 1
            End If
        End If
        If showRow Then
            GuiGridAddRow(80, kindText)
            GuiGridSetCell(80, rowIdx, 1, nameText)
            GuiGridSetCell(80, rowIdx, 2, valueText)
            rowIdx = rowIdx + 1
        End If
        idx = idx + 3
    Wend
    If wanted <> "" Then
        If matches = 0 Then
            GuiSetText(93, "Watch name not in snapshot")
        Else
            GuiSetText(93, Str$(matches) + " watch matches")
        End If
    Else
        GuiSetText(93, "All locals / globals / stack")
    End If
End Sub

Sub EditorDebugWatch()
    If debugActive And debugState = "Paused" Then
        Call EditorDebugRender()
    Else
        GuiSetText(93, "Watch is available while paused")
    End If
End Sub

Sub EditorDebugStart()
    If debugActive Then
        GuiSetText(91, "Debugger already running")
        Return
    End If
    Try
        Dim pathText As String = EditorBuildPath()
        If Not EditorValidate(pathText) Then
            Return
        End If
        StudioDebugStart(pathText, debugBreaks)
        debugActive = True
        debugState = "Starting"
        Call debugSnapshot.Clear()
        GuiGridClear(80)
        GuiSetText(91, "Starting debug target...")
        GuiStartTimer(90, 150)
    Catch problem As String
        If debugActive And debugState = "Starting" Then
            StudioDebugStop()
            debugActive = False
            debugState = "Idle"
        End If
        GuiSetText(91, problem)
    End Try
End Sub

Sub EditorDebugSend(commandText As String)
    Try
        If Not debugActive Then
            Throw "Start a debug session first"
        End If
        StudioDebugCommand(commandText)
        GuiSetText(91, "Request: " + commandText)
        If commandText = "pause" Then
            debugState = "Pausing"
        Else
            debugState = "Resuming"
        End If
    Catch problem As String
        GuiSetText(91, problem)
    End Try
End Sub

Sub EditorDebugContinue()
    Call EditorDebugSend("continue")
End Sub

Sub EditorDebugInto()
    Call EditorDebugSend("into")
End Sub

Sub EditorDebugOver()
    Call EditorDebugSend("over")
End Sub

Sub EditorDebugOut()
    Call EditorDebugSend("out")
End Sub

Sub EditorDebugPause()
    Call EditorDebugSend("pause")
End Sub

Sub EditorDebugStop()
    StudioDebugStop()
    GuiStopTimer(90)
    debugActive = False
    debugState = "Idle"
    Call debugSnapshot.Clear()
    Call EditorDebugBreakpoints()
    GuiSetText(91, "Debug target stopped")
End Sub

Sub EditorDebugPoll()
    If Not debugActive Then
        Return
    End If
    Try
        Dim changed As Boolean = StudioDebugPoll(debugSnapshot)
        If Not changed Then
            Return
        End If
        debugState = debugSnapshot.Get(0)
        Dim filePath As String = debugSnapshot.Get(1)
        Dim lineNo As Double = debugSnapshot.Get(2)
        Dim reason As String = debugSnapshot.Get(3)
        If debugState = "Paused" Then
            Call EditorDebugRender()
            GuiSetText(91, reason + " | " + StudioPathName(filePath) + ":" + Str$(lineNo))
            If filePath <> "" And lineNo > 0 Then
                Call EditorOpenPath(filePath)
                If GuiGetText(3) = docSaved(docActive) And StudioReadSource(filePath) = docSaved(docActive) Then
                    GuiEditorGotoLine(3, lineNo)
                Else
                    GuiSetText(91, reason + " | source changed since save; line " + Str$(lineNo))
                End If
            End If
        Else
            GuiSetText(91, debugState + " " + reason)
            GuiSetText(93, "Last paused snapshot")
            If debugState = "Finished" Or debugState = "Error" Then
                If filePath <> "" And lineNo > 0 Then
                    GuiSetText(91, debugState + " | " + StudioPathName(filePath) + ":" + Str$(lineNo) + " " + reason)
                End If
                debugActive = False
                GuiStopTimer(90)
            End If
        End If
    Catch problem As String
        GuiSetText(91, problem)
    End Try
End Sub

' Reusable component export: controls only, event handlers stay in BASIC.
Sub ExportComponent()
    Try
        If itemCount = 0 Then
            Throw "Add controls before exporting a component"
        End If
        Dim filePath As String = GuiSaveFileDialog("Save reusable UI (.bwc)", "*.bwc")
        If filePath = "" Then
            Return
        End If
        If Right$(filePath, 4) <> ".bwc" And Right$(filePath, 4) <> ".BWC" Then
            filePath = filePath + ".bwc"
        End If
        GuiComponentDefine("DesignerExport", formW, formH)
        Dim idx As Integer = 0
        While idx < itemCount
            Dim partName As String = "Control" + NumText(itemId(idx))
            GuiComponentAdd("DesignerExport", 0, idx + 1, partName, itemKind(idx), itemText(idx), itemX(idx), itemY(idx), itemW(idx), itemH(idx))
            If itemText(idx) <> "" Then
                If itemKind(idx) = "ComboBox" Or itemKind(idx) = "ListBox" Or itemKind(idx) = "TabControl" Then
                    GuiComponentItem("DesignerExport", partName, itemText(idx))
                    GuiComponentValue("DesignerExport", partName, 0)
                End If
                If itemKind(idx) = "DataGrid" Then
                    GuiComponentColumn("DesignerExport", partName, itemText(idx), itemW(idx))
                End If
            End If
            idx = idx + 1
        Wend
        GuiComponentSave("DesignerExport", filePath)
        GuiSetText(17, "Component saved (layout only). Use Open UI to preview.")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Component export", problem, "OK")
    End Try
End Sub

Sub ComponentExample()
    Try
        Dim filePath As String = GuiSaveFileDialog("Save component BASIC sample", "*.bas")
        If filePath = "" Then
            Return
        End If
        If Right$(filePath, 4) <> ".bas" And Right$(filePath, 4) <> ".BAS" Then
            filePath = filePath + ".bas"
        End If
        Dim nl As String = Chr$(13) + Chr$(10)
        Dim codeText As String = "' Generated reusable component example" + nl
        Dim idx As Integer = 0
        Dim firstButton As String = ""
        While idx + 3 < componentRows.Count()
            Dim partKind As String = componentRows.Get(idx + 1)
            If partKind = "BUTTON" And firstButton = "" Then
                firstButton = componentRows.Get(idx)
            End If
            idx = idx + 4
        Wend
        If firstButton <> "" Then
            codeText = codeText + "Sub ComponentClick()" + nl
            codeText = codeText + "    Print GuiEventControl()" + nl
            codeText = codeText + "End Sub" + nl + nl
        End If
        codeText = codeText + "GuiComponentLoad(" + SourceText("Loaded") + ", " + SourceText(componentPath) + ")" + nl
        codeText = codeText + "GuiWindowOpen(1, " + SourceText("Reusable component") + ", 800, 600)" + nl
        codeText = codeText + "GuiComponentMount(" + SourceText("Loaded") + ", 0, 1000, 10, 10)" + nl
        If firstButton <> "" Then
            codeText = codeText + "GuiAddHandler(GuiComponentId(" + SourceText("Loaded") + ", 1000, " + SourceText(firstButton) + "), " + SourceText("Click") + ", AddressOf ComponentClick)" + nl
        End If
        codeText = codeText + "GuiRun()" + nl
        StudioWriteSource(filePath, codeText)
        GuiSetText(15, "BASIC sample saved")
    Catch problem As String
        GuiSetText(15, problem)
    End Try
End Sub

Sub OpenComponent()
    If GuiWindowIsOpen(4) Then
        Return
    End If
    Dim madeWindow As Boolean = False
    Try
        Dim filePath As String = GuiOpenFileDialog("Open reusable UI (.bwc)", "*.bwc")
        If filePath = "" Then
            Return
        End If
        GuiComponentLoad("DesignerPreview", filePath)
        componentPath = filePath
        GuiComponentDescribe("DesignerPreview", componentRows)
        Dim widthNum As Integer = GuiComponentWidth("DesignerPreview")
        Dim heightNum As Integer = GuiComponentHeight("DesignerPreview")
        Dim winW As Integer = ClampNum(widthNum + 340, 650, 1200)
        Dim winH As Integer = ClampNum(heightNum + 100, 360, 850)
        GuiWindowOpen(4, "Component inspector", winW, winH)
        madeWindow = True
        GuiAddControl("Panel", 2, "", 400, 0, 300, 320)
        GuiControlDock(2, "Right")
        GuiAddControl("Panel", 1, "", 0, 0, 400, 320)
        GuiControlDock(1, "Fill")
        Dim rightH As Integer = GuiControlHeight(2)
        GuiAddChild(2, "Label", 11, "Named parts", 8, 8, 180, 26)
        GuiAddChild(2, "DataGrid", 12, "", 8, 40, 280, rightH - 130)
        GuiGridAddColumn(12, "Part", 95)
        GuiGridAddColumn(12, "Type", 95)
        GuiGridAddColumn(12, "ID", 60)
        GuiControlAnchor(12, "Left,Top,Right,Bottom")
        GuiAddChild(2, "Button", 13, "Save sample BASIC", 8, rightH - 84, 280, 30)
        GuiControlAnchor(13, "Left,Right,Bottom")
        GuiAddChild(2, "Label", 15, "Layout only. Events belong in BASIC.", 8, rightH - 48, 280, 42)
        GuiControlAnchor(15, "Left,Right,Bottom")
        GuiAddHandler(13, "Click", AddressOf ComponentExample)
        GuiComponentMount("DesignerPreview", 1, 1000, 8, 8)
        Dim idx As Integer = 0
        Dim rowIdx As Integer = 0
        While idx + 3 < componentRows.Count()
            Dim partName As String = componentRows.Get(idx)
            Dim partKind As String = componentRows.Get(idx + 1)
            GuiGridAddRow(12, partName)
            GuiGridSetCell(12, rowIdx, 1, partKind)
            GuiGridSetCell(12, rowIdx, 2, Str$(GuiComponentId("DesignerPreview", 1000, partName)))
            rowIdx = rowIdx + 1
            idx = idx + 4
        Wend
        GuiLayoutRefresh()
        GuiWindowModal(4, 1)
    Catch problem As String
        If madeWindow Then
            GuiWindowClose(4)
            GuiWindowSelect(1)
        End If
        Dim reply As Integer = GuiMessageBox("Component preview", problem, "OK")
    End Try
End Sub

Sub EditorBuildExe()
    Try
        If debugActive Then
            Throw "Stop debugging before Build"
        End If
        Dim pathText As String = EditorBuildPath()
        If Not EditorValidate(pathText) Then
            Return
        End If
        Dim outputPath As String = GuiSaveFileDialog("Build Windows EXE", "*.exe")
        If outputPath = "" Then
            Return
        End If
        If Right$(outputPath, 4) <> ".exe" And Right$(outputPath, 4) <> ".EXE" Then
            outputPath = outputPath + ".exe"
        End If
        Dim sizeBytes As Double = StudioBuildExe(pathText, outputPath, GuiIsChecked(96), buildAssets, False)
        GuiSetText(4, "Built " + outputPath + " | " + Str$(sizeBytes) + " bytes")
        Dim reply As Integer = GuiMessageBox("Build succeeded", outputPath, "OK")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Build failed", problem, "OK")
    End Try
End Sub

Sub EditorAssetAdd()
    Try
        If buildAssets.Count() >= 128 Then
            Throw "At most 64 deployment files"
        End If
        Dim assetPath As String = GuiOpenFileDialog("Add deployment file", "*.*")
        If assetPath = "" Then
            Return
        End If
        Dim dest As String = GuiGetText(97)
        If dest = "" Then
            dest = StudioPathName(assetPath)
        End If
        Call buildAssets.Add(assetPath)
        Call buildAssets.Add(dest)
        GuiSetText(97, "")
        GuiSetText(4, "Deployment files: " + Str$(buildAssets.Count() / 2) + " | Added " + dest)
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Add asset failed", problem, "OK")
    End Try
End Sub

Sub EditorAssetClear()
    Call buildAssets.Clear()
    GuiSetText(4, "Deployment files cleared")
End Sub

Sub EditorInspectExe()
    Try
        Dim exePath As String = GuiOpenFileDialog("Inspect Basic-WinVM EXE", "*.exe")
        If exePath = "" Then
            Return
        End If
        Dim details As String = StudioInspectExe(exePath)
        Dim reply As Integer = GuiMessageBox("EXE information", details, "OK")
    Catch problem As String
        Dim reply As Integer = GuiMessageBox("Inspect failed", problem, "OK")
    End Try
End Sub

Sub OpenCodeEditor()
    If GuiWindowIsOpen(3) Then
        Return
    End If
    GuiWindowOpen(3, "Code Studio v0.9", 1440, 900)

    GuiAddControl("Panel", 1, "", 0, 0, 1240, 154)
    GuiControlDock(1, "Top")
    GuiAddChild(1, "Button", 11, "New", 6, 6, 64, 30)
    GuiAddChild(1, "Button", 12, "Generate", 76, 6, 86, 30)
    GuiAddChild(1, "Button", 13, "Open", 168, 6, 66, 30)
    GuiAddChild(1, "Button", 14, "Project", 240, 6, 80, 30)
    GuiAddChild(1, "Button", 15, "Save", 326, 6, 66, 30)
    GuiAddChild(1, "Button", 16, "Save As", 398, 6, 78, 30)
    GuiAddChild(1, "Button", 17, "Save All", 482, 6, 78, 30)
    GuiAddChild(1, "Button", 18, "Check", 566, 6, 68, 30)
    GuiAddChild(1, "Button", 19, "Run", 640, 6, 64, 30)
    GuiAddChild(1, "Button", 20, "Close Tab", 710, 6, 82, 30)
    GuiAddChild(1, "Button", 21, "Close IDE", 798, 6, 84, 30)
    GuiAddChild(1, "Button", 22, "Open Error", 888, 6, 98, 30)

    GuiAddChild(1, "Label", 28, "Find", 6, 48, 38, 24)
    GuiAddChild(1, "TextBox", 30, "", 46, 44, 146, 28)
    GuiAddChild(1, "Label", 29, "With", 198, 48, 44, 24)
    GuiAddChild(1, "TextBox", 31, "", 242, 44, 146, 28)
    GuiAddChild(1, "Button", 32, "Find Next", 394, 44, 86, 28)
    GuiAddChild(1, "Button", 33, "Replace All", 486, 44, 96, 28)
    GuiAddChild(1, "Button", 34, "Indent", 588, 44, 74, 28)
    GuiAddChild(1, "Button", 35, "Highlight", 668, 44, 84, 28)
    GuiAddChild(1, "Button", 36, "Set Entry", 758, 44, 86, 28)
    GuiAddChild(1, "Label", 43, "Line", 854, 48, 34, 24)
    GuiAddChild(1, "TextBox", 37, "", 894, 44, 70, 28)
    GuiAddChild(1, "Button", 38, "Go To", 970, 44, 70, 28)

    GuiAddChild(1, "Button", 81, "Debug", 6, 78, 74, 30)
    GuiAddChild(1, "Button", 82, "Toggle BP", 86, 78, 94, 30)
    GuiAddChild(1, "Button", 83, "Clear BP", 186, 78, 82, 30)
    GuiAddChild(1, "Button", 84, "Continue", 274, 78, 90, 30)
    GuiAddChild(1, "Button", 85, "Step Into", 370, 78, 82, 30)
    GuiAddChild(1, "Button", 86, "Step Over", 458, 78, 92, 30)
    GuiAddChild(1, "Button", 87, "Step Out", 556, 78, 82, 30)
    GuiAddChild(1, "Button", 88, "Pause", 644, 78, 64, 30)
    GuiAddChild(1, "Button", 89, "Stop", 714, 78, 62, 30)
    GuiAddChild(1, "TextBox", 92, "", 782, 78, 148, 30)
    GuiAddChild(1, "Button", 94, "Watch", 936, 78, 68, 30)
    GuiAddChild(1, "Label", 93, "All locals / globals / stack", 1010, 82, 235, 24)

    GuiAddChild(1, "Button", 95, "Build EXE", 6, 114, 100, 30)
    GuiAddChild(1, "CheckBox", 96, "GUI EXE (no console)", 112, 114, 186, 30)
    GuiAddChild(1, "Label", 101, "Asset destination", 306, 118, 125, 24)
    GuiAddChild(1, "TextBox", 97, "", 438, 114, 220, 30)
    GuiAddChild(1, "Button", 98, "Add asset", 664, 114, 94, 30)
    GuiAddChild(1, "Button", 99, "Clear assets", 764, 114, 106, 30)
    GuiAddChild(1, "Button", 100, "Inspect EXE", 876, 114, 110, 30)

    GuiAddControl("Label", 4, "", 0, 0, 1240, 28)
    GuiControlDock(4, "Bottom")
    GuiAddControl("TabControl", 5, "", 0, 84, 1240, 28)
    GuiControlDock(5, "Top")

    GuiAddControl("Panel", 6, "", 0, 112, 248, 600)
    GuiControlDock(6, "Left")
    GuiAddChild(6, "Label", 9, "Project files", 8, 8, 230, 22)
    GuiAddChild(6, "Button", 8, "Refresh", 8, 34, 230, 30)
    GuiAddChild(6, "ListBox", 7, "", 8, 70, 230, 500)
    GuiControlAnchor(7, "Left,Top,Right,Bottom")

    GuiAddControl("DataGrid", 40, "", 248, 540, 992, 150)
    GuiControlDock(40, "Bottom")
    GuiGridAddColumn(40, "Severity", 80)
    GuiGridAddColumn(40, "File", 225)
    GuiGridAddColumn(40, "Line", 72)
    GuiGridAddColumn(40, "Message", 540)

    GuiAddControl("Label", 91, "Debugger ready | Save a file and click Debug", 248, 510, 992, 26)
    GuiControlDock(91, "Bottom")
    GuiAddControl("DataGrid", 80, "", 248, 370, 992, 150)
    GuiControlDock(80, "Bottom")
    GuiGridAddColumn(80, "Scope", 110)
    GuiGridAddColumn(80, "Name / procedure", 220)
    GuiGridAddColumn(80, "Value / call site", 650)

    GuiAddControl("Label", 50, "", 248, 112, 66, 428)
    GuiControlDock(50, "Left")
    GuiAddControl("Panel", 60, "", 1060, 112, 318, 490)
    GuiControlDock(60, "Right")
    GuiAddChild(60, "Label", 62, "IntelliSense", 8, 6, 166, 22)
    GuiAddChild(60, "CheckBox", 66, "Auto", 220, 6, 85, 24)
    GuiSetChecked(66, True)
    GuiAddChild(60, "Button", 63, "Suggest", 8, 34, 86, 30)
    GuiAddChild(60, "Button", 64, "Outline", 100, 34, 86, 30)
    GuiAddChild(60, "Button", 65, "Insert / Go", 192, 34, 116, 30)
    GuiAddChild(60, "DataGrid", 61, "", 8, 74, 300, 300)
    GuiGridAddColumn(61, "Symbol", 148)
    GuiGridAddColumn(61, "Kind / Line", 132)
    GuiControlAnchor(61, "Left,Top,Right,Bottom")
    GuiAddChild(60, "Label", 67, "", 8, 382, 300, 92)
    GuiControlAnchor(67, "Left,Right,Bottom")

    GuiAddControl("CodeEditor", 3, "", 314, 112, 926, 428)
    GuiControlDock(3, "Fill")
    GuiControlFont(3, "Consolas", 11, False, False, False)
    GuiEditorGutter(3, 50)

    Dim resetIdx As Integer = 0
    While resetIdx < 16
        docPath(resetIdx) = ""
        docText(resetIdx) = ""
        docSaved(resetIdx) = ""
        resetIdx = resetIdx + 1
    Wend
    docCount = 0
    docActive = -1
    projectEntry = ""
    Call projectFiles.Clear()
    Call diagnostics.Clear()
    Call intelSources.Clear()
    Call intelRows.Clear()
    intelMode = 0
    StudioDebugStop()
    debugActive = False
    debugState = "Idle"
    Call debugBreaks.Clear()
    Call debugSnapshot.Clear()
    Call buildAssets.Clear()
    Call EditorAppend("", BuildSource(), "")
    Call EditorColor()

    GuiAddHandler(5, "SelectionChanged", AddressOf EditorTabChanged)
    GuiAddHandler(7, "SelectionChanged", AddressOf EditorProjectSelection)
    GuiAddHandler(8, "Click", AddressOf EditorRefreshProject)
    GuiAddHandler(11, "Click", AddressOf EditorNew)
    GuiAddHandler(12, "Click", AddressOf EditorGenerate)
    GuiAddHandler(13, "Click", AddressOf EditorOpenFile)
    GuiAddHandler(14, "Click", AddressOf EditorOpenProject)
    GuiAddHandler(15, "Click", AddressOf EditorSave)
    GuiAddHandler(16, "Click", AddressOf EditorSaveAs)
    GuiAddHandler(17, "Click", AddressOf EditorSaveAll)
    GuiAddHandler(18, "Click", AddressOf EditorCheck)
    GuiAddHandler(19, "Click", AddressOf EditorRun)
    GuiAddHandler(20, "Click", AddressOf EditorCloseTab)
    GuiAddHandler(21, "Click", AddressOf EditorClose)
    GuiAddHandler(22, "Click", AddressOf EditorJumpError)
    GuiAddHandler(32, "Click", AddressOf EditorFindNext)
    GuiAddHandler(33, "Click", AddressOf EditorReplace)
    GuiAddHandler(34, "Click", AddressOf EditorIndent)
    GuiAddHandler(35, "Click", AddressOf EditorColor)
    GuiAddHandler(36, "Click", AddressOf EditorSetEntry)
    GuiAddHandler(38, "Click", AddressOf EditorGoLine)
    GuiAddHandler(40, "SelectionChanged", AddressOf EditorJumpError)
    GuiAddHandler(3, "TextChanged", AddressOf EditorChanged)
    GuiAddHandler(3, "KeyUp", AddressOf EditorKeyUp)
    GuiAddHandler(3, "MouseUp", AddressOf EditorMouseUp)
    GuiAddHandler(61, "SelectionChanged", AddressOf EditorIntelPick)
    GuiAddHandler(63, "Click", AddressOf EditorIntelSuggest)
    GuiAddHandler(64, "Click", AddressOf EditorIntelOutline)
    GuiAddHandler(65, "Click", AddressOf EditorIntelApply)
    GuiAddHandler(66, "CheckedChanged", AddressOf EditorIntelAuto)
    GuiAddHandler(81, "Click", AddressOf EditorDebugStart)
    GuiAddHandler(82, "Click", AddressOf EditorDebugToggle)
    GuiAddHandler(83, "Click", AddressOf EditorDebugClear)
    GuiAddHandler(84, "Click", AddressOf EditorDebugContinue)
    GuiAddHandler(85, "Click", AddressOf EditorDebugInto)
    GuiAddHandler(86, "Click", AddressOf EditorDebugOver)
    GuiAddHandler(87, "Click", AddressOf EditorDebugOut)
    GuiAddHandler(88, "Click", AddressOf EditorDebugPause)
    GuiAddHandler(89, "Click", AddressOf EditorDebugStop)
    GuiAddHandler(94, "Click", AddressOf EditorDebugWatch)
    GuiAddHandler(95, "Click", AddressOf EditorBuildExe)
    GuiAddHandler(98, "Click", AddressOf EditorAssetAdd)
    GuiAddHandler(99, "Click", AddressOf EditorAssetClear)
    GuiAddHandler(100, "Click", AddressOf EditorInspectExe)
    GuiStartTimer(90, 150)
    GuiAddHandler(90, "Tick", AddressOf EditorDebugPoll)
    GuiStopTimer(90)

    GuiEditorLockClose()
    GuiWindowModal(3, 1)
End Sub

GuiWindowOpen(1, "Basic-WinVM Form Studio v0.9", 1180, 780)

GuiAddControl("Panel", 1, "", 0, 0, 175, 600)
GuiControlDock(1, "Left")
GuiAddControl("Splitter", 2, "", 175, 0, 7, 600)
GuiControlDock(2, "Left")
GuiSplitterBind(2, 1, 160, 260)

GuiAddControl("Panel", 3, "", 960, 0, 220, 600)
GuiControlDock(3, "Right")
GuiAddControl("Splitter", 4, "", 953, 0, 7, 600)
GuiControlDock(4, "Right")
GuiSplitterBind(4, 3, 205, 300)

GuiAddControl("Canvas", 5, "", 182, 0, 760, 600)
GuiControlDock(5, "Fill")

' Toolbox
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
GuiAddItem(11, "RadioButton")
GuiAddItem(11, "ProgressBar")
GuiAddItem(11, "Panel")
GuiAddItem(11, "DataGrid")
GuiAddItem(11, "TreeView")
GuiAddItem(11, "TabControl")
GuiAddItem(11, "MultiLineTextBox")
GuiAddItem(11, "PasswordBox")
GuiAddItem(11, "RichTextBox")
GuiAddItem(11, "HScrollBar")
GuiAddItem(11, "VScrollBar")
GuiAddItem(11, "DatePicker")
GuiAddItem(11, "ImageBox")
GuiAddItem(11, "Canvas")
GuiAddItem(11, "CodeEditor")
GuiAddItem(11, "ToolBar")
GuiAddItem(11, "StatusBar")
GuiSelectItem(11, 0)

GuiAddChild(1, "CheckBox", 12, "Snap to grid", 10, 220, 145, 25)
GuiSetChecked(12, True)

GuiAddChild(1, "Button", 13, "Preview", 10, 260, 145, 34)
GuiAddChild(1, "Button", 14, "Export BASIC", 10, 300, 145, 34)
GuiAddChild(1, "Button", 15, "Duplicate", 10, 340, 145, 34)
GuiAddChild(1, "Button", 16, "Delete", 10, 380, 145, 34)
GuiAddChild(1, "Label", 17, "Choose a tool, then click the form.", 10, 648, 145, 62)
GuiAddChild(1, "Button", 18, "Save", 10, 425, 70, 30)
GuiAddChild(1, "Button", 19, "Load", 85, 425, 70, 30)
GuiAddChild(1, "Button", 40, "Undo", 10, 462, 70, 30)
GuiAddChild(1, "Button", 41, "Redo", 85, 462, 70, 30)
GuiAddChild(1, "Button", 42, "New form", 10, 500, 145, 30)
GuiAddChild(1, "Button", 43, "Code editor", 10, 537, 145, 34)
GuiAddChild(1, "Button", 44, "Save UI (.bwc)", 10, 578, 145, 30)
GuiAddChild(1, "Button", 45, "Open UI (.bwc)", 10, 613, 145, 30)

' Property editor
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
GuiAddChild(3, "Label", 33, "Button click message", 10, 345, 190, 20)
GuiAddChild(3, "TextBox", 34, "", 10, 368, 190, 26)
GuiAddChild(3, "Label", 35, "Align to form", 10, 410, 190, 20)
GuiAddChild(3, "ComboBox", 36, "", 10, 433, 190, 160)
GuiAddItem(36, "Left")
GuiAddItem(36, "Right")
GuiAddItem(36, "Top")
GuiAddItem(36, "Bottom")
GuiAddItem(36, "Center X")
GuiAddItem(36, "Center Y")
GuiSelectItem(36, 0)
GuiAddChild(3, "Button", 37, "Align", 10, 470, 190, 32)

GuiControlFont(10, "Segoe UI", 12, True, False, False)
GuiControlFont(20, "Segoe UI", 12, True, False, False)
GuiControlFont(5, "Segoe UI", 10, False, False, False)

GuiAddHandler(5, "MouseDown", AddressOf DesignerDown)
GuiAddHandler(5, "MouseMove", AddressOf DesignerMove)
GuiAddHandler(5, "MouseUp", AddressOf DesignerUp)
GuiAddHandler(5, "KeyDown", AddressOf DesignerKey)

GuiAddHandler(12, "CheckedChanged", AddressOf GridChanged)
GuiAddHandler(13, "Click", AddressOf PreviewForm)
GuiAddHandler(14, "Click", AddressOf ExportForm)
GuiAddHandler(15, "Click", AddressOf DuplicateItem)
GuiAddHandler(16, "Click", AddressOf DeleteItem)
GuiAddHandler(32, "Click", AddressOf ApplyProperties)

GuiAddHandler(18, "Click", AddressOf SaveProject)
GuiAddHandler(19, "Click", AddressOf LoadProject)
GuiAddHandler(40, "Click", AddressOf UndoEdit)
GuiAddHandler(41, "Click", AddressOf RedoEdit)
GuiAddHandler(42, "Click", AddressOf NewProject)
GuiAddHandler(43, "Click", AddressOf OpenCodeEditor)
GuiAddHandler(44, "Click", AddressOf ExportComponent)
GuiAddHandler(45, "Click", AddressOf OpenComponent)
GuiAddHandler(37, "Click", AddressOf AlignItem)

Call RecordHistory()
Call ShowProperties()
Call RenderDesigner()

GuiRun()

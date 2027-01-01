Import "stockcore.bas"
Import "./stockcore.bas"

' No keyboard input is needed. A failed check throws and ends the program.
Dim passed As Integer = 0
Dim changeCount As Integer = 0
Dim saleCount As Integer = 0
Dim saleUnits As Integer = 0
Dim saleValue As Double = 0
Dim eventOrder As Integer = 0
Dim skippedCount As Integer = 0

Sub Check(labelText As String, condition As Boolean)
    If Not condition Then
        Throw "FAIL: " + labelText
    End If
    passed = passed + 1
    Print "[PASS] " + labelText
End Sub

Sub OnStock(qty As Integer)
    changeCount = changeCount + 1
End Sub

Sub OnSale(qty As Integer, amount As Double)
    saleCount = saleCount + 1
    saleUnits = qty
    saleValue = amount
    eventOrder = eventOrder * 10 + 1
End Sub

Sub AuditSale(qty As Integer, amount As Double)
    eventOrder = eventOrder * 10 + 2
End Sub

Sub BrokenSale(qty As Integer, amount As Double)
    Throw "Event handler failure"
End Sub

Sub SkippedSale(qty As Integer, amount As Double)
    skippedCount = skippedCount + 1
End Sub

Print "STOCKDESK - FEATURE SELF-TEST"
Print "-----------------------------"

Dim outerValue As Integer = 10
Block
    Dim outerValue As Integer = 99
    Call Check("01 lexical block shadowing", outerValue = 99)
End Block
Call Check("02 outer scope restored", outerValue = 10)

Const price As Double = 125.5
Call Check("03 module import and constant", StockCore.MaxStock = 1000)
Call Check("04 recursive function and call frames", StockCore.SumUnits(5) = 15)

Dim item As StockCore.StockItem = New StockCore.StockItem()
Dim other As StockCore.StockItem = New StockCore.StockItem()
Dim aliasRef As StockCore.StockItem = item

Call item.Configure("P-001", "Notebook", price)
Call other.Configure("P-002", "Pen", 50.0)

Call Check("05 class field and string", item.CaptionText = "Notebook")
Call Check("06 boolean field", item.ActiveFlag = True)

AddHandler item.StockChanged, AddressOf OnStock
AddHandler item.SaleCompleted, AddressOf OnSale
AddHandler aliasRef.SaleCompleted, AddressOf AuditSale
AddHandler item.SaleCompleted, AddressOf OnSale

aliasRef.Quantity = 10
Call Check("07 property get/set and reference alias", item.Quantity = 10)
Call Check("08 property setter raises event", changeCount = 1)

Call item.Receive(5)
Call Check("09 sub method and independent call frame", item.Quantity = 15)

Call other.Receive(2)
Call Check("10 independent object instances", other.Quantity = 2 And item.Quantity = 15)
Call Check("11 instance-owned subscriptions", changeCount = 2)

Dim amount As Double = item.Sell(3)
Call Check("12 function method and double result", amount = 376.5)
Call Check("13 sale updates stock", item.Quantity = 12)
Call Check("14 event argument values", saleUnits = 3 And saleValue = 376.5)
Call Check("15 event handlers in registration order", eventOrder = 12 And saleCount = 1)

Dim info As StockCore.StockSummary = item.GetSummary()
Call Check("16 struct returned by function method", info.Units = 12 And info.Worth = 1506.0)
Call Check("17 getter-only property", item.StockValue = 1506.0)

Dim receipt As StockCore.Receipt = StockCore.MakeReceipt(item.SkuCode, saleUnits, amount)
Call Check("18 type fields and module function", receipt.SkuCode = "P-001" And receipt.Approved)
Dim copied As StockCore.Receipt = receipt
receipt.Units = 99
Call Check("19 value-copy semantics of Type", copied.Units = 3)

Dim caughtText As String = ""
Dim cleanup As Integer = 0

Try
    Dim rejectedAmount As Double = item.Sell(100)
Catch message As String
    caughtText = message
Finally
    cleanup = cleanup + 1
End Try

Call Check("20 exception across method call", caughtText = "Insufficient stock")
Call Check("21 finally and stock after rejected sale", cleanup = 1 And item.Quantity = 12)

Dim nestedCleanup As Boolean = False
Dim nestedMessage As String = ""
Try
    Try
        Throw "Manual failure"
    Finally
        nestedCleanup = True
    End Try
Catch message As String
    nestedMessage = message
End Try
Call Check("22 nested try and exception propagation", nestedCleanup And nestedMessage = "Manual failure")

Dim normalCleanup As Boolean = False
Dim wrongCatch As Boolean = False
Try
    Dim value As Integer = 7
Catch
    wrongCatch = True
Finally
    normalCleanup = True
End Try
Call Check("23 finally on normal exit", normalCleanup And Not wrongCatch)

Dim confirmed As Integer = StockCore.ReturnWithCleanup(42)
Call Check("24 return executes finally", confirmed = 42 And StockCore.CleanupRuns = 1)

RemoveHandler item.SaleCompleted, AddressOf OnSale
RemoveHandler aliasRef.SaleCompleted, AddressOf AuditSale
Dim secondAmount As Double = item.Sell(1)
Call Check("25 remove handlers", secondAmount = 125.5 And saleCount = 1 And eventOrder = 12)

RemoveHandler item.StockChanged, AddressOf OnStock
item.Quantity = 0
Call Check("26 event unsubscribe through alias", changeCount = 4 And aliasRef.Quantity = 0)

Dim i As Integer = 0
Dim runningSum As Integer = 0
For i = 1 To 3
    runningSum = runningSum + i
Next i
Call Check("27 for loop", runningSum = 6)

While runningSum > 0
    runningSum = runningSum - 1
Wend
Call Check("28 while loop", runningSum = 0)

Dim daily(2) As Integer
daily(0) = 2
daily(1) = 3
daily(2) = 4
Call Check("29 original BASIC numeric array", daily(0) + daily(1) + daily(2) = 9)

Dim absent As StockCore.StockItem
Dim nullMessage As String = ""
Try
    Call absent.Ping()
Catch message As String
    nullMessage = message
End Try
Call Check("30 null receiver rejection", nullMessage = "Object variable not set")

Dim third As StockCore.StockItem = New StockCore.StockItem()
Call third.Configure("P-003", "Eraser", 25.0)
Call third.Receive(2)
AddHandler third.SaleCompleted, AddressOf BrokenSale
AddHandler third.SaleCompleted, AddressOf SkippedSale

Dim eventMessage As String = ""
Dim eventCleanup As Boolean = False
Try
    Dim failedAmount As Double = third.Sell(1)
Catch message As String
    eventMessage = message
Finally
    eventCleanup = True
End Try
Call Check("31 exception from event callback", eventMessage = "Event handler failure" And eventCleanup)
Call Check("32 remaining callbacks cancelled", skippedCount = 0)

' The sale updates stock before notifying subscribers; no transaction rollback.
Call Check("33 object state survives unwinding", third.Quantity = 1)

Print "-----------------------------"
Print "ALL CHECKS PASSED: "; passed

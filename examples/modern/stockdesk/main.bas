Import "stockcore.bas"

' STOCKDESK - small console inventory and sale application.
Dim item As StockCore.StockItem = New StockCore.StockItem()
Dim finished As Boolean = False
Dim selection As Integer = 0
Dim qty As Integer = 0
Dim salesTotal As Double = 0

Sub ShowStock(qty As Integer)
    Print "[EVENT] Stock changed: "; qty
End Sub

Sub ShowSale(qty As Integer, amount As Double)
    Print "[EVENT] Sale: "; qty; " units, amount "; amount
End Sub

Call item.Configure("P-001", "Notebook", 125.5)
AddHandler item.StockChanged, AddressOf ShowStock
AddHandler item.SaleCompleted, AddressOf ShowSale
Call item.Receive(10)

Print
Print "======================================"
Print "             STOCKDESK"
Print "       Inventory and Sales"
Print "======================================"

While Not finished
    Print
    Print "1. Current inventory"
    Print "2. Receive stock"
    Print "3. Sell stock"
    Print "4. Sales report"
    Print "0. Exit"

    Try
        Input "Select menu: ", selection

        If selection = 1 Then
            Dim info As StockCore.StockSummary = item.GetSummary()
            Print "Item: "; item.SkuCode; " / "; item.CaptionText
            Print "Unit price: "; item.UnitPrice
            Print "Quantity: "; info.Units
            Print "Stock value: "; info.Worth
            Print "Active: "; info.ActiveFlag
        End If

        If selection = 2 Then
            Input "Receive quantity: ", qty
            Call item.Receive(qty)
        End If

        If selection = 3 Then
            Input "Sale quantity: ", qty
            Dim amount As Double = item.Sell(qty)
            Dim bill As StockCore.Receipt = StockCore.MakeReceipt(item.SkuCode, qty, amount)
            salesTotal = salesTotal + bill.Amount
            Print "--------- RECEIPT ---------"
            Print "SKU: "; bill.SkuCode
            Print "Units: "; bill.Units
            Print "Amount: "; bill.Amount
            Print "Approved: "; bill.Approved
            Print "---------------------------"
        End If

        If selection = 4 Then
            Print "Total sold amount: "; salesTotal
            Print "Remaining stock: "; item.Quantity
            Print "Inventory value: "; item.StockValue
        End If

        If selection = 0 Then
            finished = True
        End If

        If selection < 0 Or selection > 4 Then
            Print "Invalid menu"
        End If

    Catch message As String
        If message = "unexpected end of input" Then
            finished = True
        Else
            Print "[ERROR] "; message
        End If
    Finally
        Print "--------------------------------------"
    End Try
Wend

RemoveHandler item.StockChanged, AddressOf ShowStock
RemoveHandler item.SaleCompleted, AddressOf ShowSale
Print "Session total: "; salesTotal
Print "Goodbye."

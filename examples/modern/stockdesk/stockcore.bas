Module StockCore
    Const MaxStock As Integer = 1000
    Dim CleanupRuns As Integer = 0

    Type Receipt
        SkuCode As String
        Units As Integer
        Amount As Double
        Approved As Boolean
    End Type

    Struct StockSummary
        Units As Integer
        Worth As Double
        ActiveFlag As Boolean
    End Struct

    Class StockItem
        Dim SkuCode As String
        Dim CaptionText As String
        Dim UnitPrice As Double
        Dim Stored As Integer
        Dim ActiveFlag As Boolean

        Event StockChanged(qty As Integer)
        Event SaleCompleted(qty As Integer, amount As Double)

        Sub Configure(skuText As String, caption As String, price As Double)
            If price < 0 Then
                Throw "Invalid unit price"
            End If
            Me.SkuCode = skuText
            Me.CaptionText = caption
            Me.UnitPrice = price
            Me.Stored = 0
            Me.ActiveFlag = True
        End Sub

        Property Get Quantity() As Integer
            Return Me.Stored
        End Property

        Property Set Quantity(n As Integer)
            If n < 0 Then
                Throw "Stock cannot be negative"
            End If
            If n > MaxStock Then
                Throw "Stock limit exceeded"
            End If
            Me.Stored = n
            RaiseEvent StockChanged(n)
        End Property

        Property Get StockValue() As Double
            Return Me.Stored * Me.UnitPrice
        End Property

        Sub Receive(n As Integer)
            If n <= 0 Then
                Throw "Quantity must be positive"
            End If
            Me.Quantity = Me.Stored + n
        End Sub

        Function Sell(n As Integer) As Double
            If Not Me.ActiveFlag Then
                Throw "Item is inactive"
            End If
            If n <= 0 Then
                Throw "Quantity must be positive"
            End If
            If n > Me.Stored Then
                Throw "Insufficient stock"
            End If

            Dim saleAmount As Double = n * Me.UnitPrice
            Me.Quantity = Me.Stored - n
            RaiseEvent SaleCompleted(n, saleAmount)
            Return saleAmount
        End Function

        Function GetSummary() As StockSummary
            Dim info As StockSummary
            info.Units = Me.Quantity
            info.Worth = Me.StockValue
            info.ActiveFlag = Me.ActiveFlag
            Return info
        End Function

        Sub Ping()
            ' Intentionally no field access: tests null receiver validation.
        End Sub
    End Class

    Function MakeReceipt(skuText As String, qty As Integer, totalAmount As Double) As Receipt
        Dim result As Receipt
        result.SkuCode = skuText
        result.Units = qty
        result.Amount = totalAmount
        result.Approved = True
        Return result
    End Function

    Function SumUnits(n As Integer) As Integer
        If n <= 0 Then
            Return 0
        End If
        Return n + SumUnits(n - 1)
    End Function

    Function ReturnWithCleanup(n As Integer) As Integer
        Try
            Return n
        Finally
            CleanupRuns = CleanupRuns + 1
        End Try
    End Function
End Module

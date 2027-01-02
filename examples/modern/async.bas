Async Function Work(n As Integer, milliseconds As Integer) As Integer
    Await Delay(milliseconds)
    Return n * 2
End Function

Print "=== ASYNC TEST ==="

Dim jobA As Task = Work(10, 30)
Dim jobB As Task = Work(20, 10)

Print "Tasks created"
Print Await jobA
Print Await jobB
Print Await jobA

Print "=== NESTED AWAIT ==="

Async Function AddResults() As Integer
    Dim first As Task = Work(3, 5)
    Dim second As Task = Work(4, 5)

    Return (Await first) + (Await second)
End Function

Print Await AddResults()

Print "=== EXCEPTION TEST ==="

Async Function Broken() As Integer
    Try
        Await Delay(1)
        Throw "Async failure"
    Finally
        Print "Worker cleanup"
    End Try
End Function

Try
    Print Await Broken()
Catch message As String
    Print message
Finally
    Print "Caller cleanup"
End Try

Dim absent As Task

Try
    Print Await absent
Catch message As String
    Print message
End Try
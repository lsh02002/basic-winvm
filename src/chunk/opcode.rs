// Each row: instruction = stable bytecode ID => has a u32 operand.
// Do not change existing IDs. Add new instructions using unused IDs.
macro_rules! define_opcodes {
    ($($name:ident = $id:literal => $has_operand:literal,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(u16)]
        pub enum Op {
            $($name = $id,)+
        }

        // 255번은 Extended Opcode 접두사로 예약
        const _: () = {
            $(
                assert!(
                    $id != 255,
                    "Opcode 255 is reserved"
                );
            )+
        };

        impl Op {
            pub fn decode(id: u16) -> Result<Self, String> {
                match id {
                    $($id => Ok(Self::$name),)+

                    _ => Err(
                        format!("unknown opcode {}", id)
                    ),
                }
            }

            pub fn has_operand(self) -> bool {
                match self {
                    $(Self::$name => $has_operand,)+
                }
            }

            pub fn encoded_len(self) -> usize {
                if (self as u16) < 255 {
                    1
                } else {
                    3
                }
            }
        }
    };
}

define_opcodes! {
    Constant = 0 => true,
    GetGlobal = 1 => true,
    SetGlobal = 2 => true,
    Add = 3 => false,
    Sub = 4 => false,
    Mul = 5 => false,
    Div = 6 => false,
    Neg = 7 => false,
    Eq = 8 => false,
    Ne = 9 => false,
    Lt = 10 => false,
    Le = 11 => false,
    Gt = 12 => false,
    Ge = 13 => false,
    Print = 14 => false,
    Jump = 15 => true,
    JumpIfFalse = 16 => true,
    Halt = 17 => false,
    ForCheck = 18 => false,
    Input = 19 => false,
    PrintString = 20 => true,
    StringConstant = 21 => true,
    InputString = 22 => false,
    PrintComma = 23 => false,
    PrintSemi = 24 => false,
    PrintTab = 25 => false,
    PrintSpc = 26 => false,
    PrintNewline = 27 => false,
    PrintZone = 28 => false,
    Locate = 29 => true,
    List = 30 => false,
    Stop = 31 => false,
    Cls = 32 => false,
    Color = 33 => true,
    InputRaw = 34 => false,
    InputStringRaw = 35 => false,
    Tron = 36 => false,
    Troff = 37 => false,
    InkeyString = 38 => false,
    InputDollar = 39 => false,
    ReadData = 40 => false,
    DimArray = 41 => true,
    GetArray = 42 => true,
    SetArray = 43 => true,
    OnGoto = 44 => true,
    SetErrorHandler = 45 => true,
    ClearErrorHandler = 46 => false,
    Resume = 47 => false,
    ResumeNext = 48 => false,
    ResumeAt = 49 => true,
    Gosub = 50 => true,
    Return = 51 => false,
    OnGosub = 52 => true,
    OnKeyGosub = 53 => true,
    ClearKeyHandler = 54 => false,
    KeyOn = 55 => false,
    KeyOff = 56 => false,
    KeyStop = 57 => false,
    CallString = 58 => true,
    CallBuiltin = 59 => true,
    Randomize = 60 => true,
    RaiseError = 61 => false,
    And = 62 => false,
    Or = 63 => false,
    Xor = 64 => false,
    Mod = 65 => false,
    Not = 66 => false,
    Eqv = 67 => false,
    Imp = 68 => false,
    Pow = 69 => false,
    IntDiv = 70 => false,
    RestoreData = 71 => true,
    DefineFn = 72 => true,
    CallUser = 73 => true,
    GetLocal = 74 => true,
    ReturnFn = 75 => false,
    Screen = 76 => true,
    Pset = 77 => true,
    Preset = 78 => true,
    Point = 79 => false,
    Line = 80 => true,
    Circle = 81 => true,
    Paint = 82 => true,
    Pcopy = 83 => false,
    GetSprite = 84 => true,
    PutSprite = 85 => true,
    Width = 86 => false,
    Palette = 87 => true,
    KeyDefine = 88 => false,
    KeyDisplay = 89 => true,
    MapCoord = 90 => true,
    SetView = 91 => true,
    SetWindow = 92 => true,
    PointCoord = 93 => false,
    ScreenChar = 94 => false,
    Draw = 95 => false,
    OpenFile = 96 => true,
    CloseFile = 97 => false,
    CloseAll = 98 => false,
    FileWrite = 99 => true,
    FileFinish = 100 => true,
    FileRead = 101 => true,
    KillFile = 102 => false,
    RenameFile = 103 => false,
    FilesList = 104 => false,
    Poke = 105 => false,
    DefSeg = 106 => true,
    Beep = 107 => false,
    System = 108 => false,
    SetTime = 109 => false,
    PrintUsing = 110 => true,
    PlayMusic = 111 => false,
    Sound = 112 => false,
    SetLocal = 113 => true,
    BoolConstant = 114 => true,
    ParseBoolean = 115 => false,
    NewRecord = 116 => true,
    GetField = 117 => true,
    SetFieldPath = 118 => true,
    NewObject  = 119 => true,
    NullObject = 120 => true,
    AddHandler    = 121 => true,
    RemoveHandler = 122 => true,
    RaiseEvent    = 123 => true,
    EnterTry     = 124 => true,
    LeaveTry     = 125 => false,
    EndFinally   = 126 => false,
    Throw        = 127 => false,
    GetException = 128 => false,
    NewCollection         = 129 => true,
    NullCollection        = 130 => true,
    ListAdd               = 131 => false,
    DictionaryAdd         = 132 => false,
    CollectionGet         = 133 => false,
    CollectionSet         = 134 => false,
    CollectionRemove      = 135 => false,
    CollectionCount       = 136 => false,
    CollectionClear       = 137 => false,
    ListContains          = 138 => false,
    DictionaryContainsKey = 139 => false,
    ListInsert            = 140 => false,
    MakeClosure = 141 => true,
    CallClosure = 142 => true,
    NullClosure = 143 => false,
    SpawnTask = 144 => true,
    AwaitTask = 145 => false,
    DelayTask = 146 => false,
    NullTask  = 147 => false,
    Discard   = 148 => false,

    GuiOpen   = 149 => false,
    GuiRun    = 150 => false,
    GuiClose  = 151 => false,
    GuiPoll   = 152 => false,
    GuiIsOpen = 153 => false,

    GuiAddControl    = 154 => false,
    GuiSetText       = 155 => false,
    GuiGetText       = 156 => false,
    GuiSetChecked    = 157 => false,
    GuiIsChecked     = 158 => false,
    GuiAddItem       = 159 => false,
    GuiSelectItem    = 160 => false,
    GuiSelectedIndex = 161 => false,
    GuiAddHandler    = 162 => true,
    GuiRemoveHandler = 163 => true,

    GuiSetProgress = 164 => false,
    GuiGetProgress = 165 => false,
    GuiAddMenuItem = 166 => false,
    GuiStartTimer = 167 => false,
    GuiStopTimer = 168 => false,
    GuiMessageBox = 169 => false,

    // File Dialog
    GuiOpenFileDialog = 170 => false,
    GuiSaveFileDialog = 171 => false,

    // DataGrid
    GuiGridAddColumn   = 172 => false,
    GuiGridAddRow      = 173 => false,
    GuiGridSetCell     = 174 => false,
    GuiGridGetCell     = 175 => false,
    GuiGridSelectedRow = 176 => false,
    GuiGridRowCount    = 177 => false,
    GuiGridClear       = 178 => false,

    // TreeView
    GuiTreeAddNode      = 179 => false,
    GuiTreeSelectedNode = 180 => false,

    // TabControl
    GuiTabAdd           = 181 => false,
    GuiTabAttach        = 182 => false,
    GuiTabSelect        = 183 => false,
    GuiTabSelectedIndex = 184 => false,

    // SQLite
    DbOpen        = 185 => false,
    DbClose       = 186 => false,
    DbExecute     = 187 => true,
    DbQuery       = 188 => true,
    DbRowCount    = 189 => false,
    DbColumnCount = 190 => false,
    DbColumnName  = 191 => false,
    DbGet         = 192 => false,
    DbIsNull      = 193 => false,
    DbAffectedRows = 194 => false,

    // Transaction
    DbBegin       = 195 => false,
    DbCommit      = 196 => false,
    DbRollback    = 197 => false,

    // DataGrid Binding
    DbGridQuery   = 198 => true,

    // Multi Window
    GuiWindowOpen     = 199 => false,
    GuiWindowSelect   = 200 => false,
    GuiWindowClose    = 201 => false,
    GuiWindowIsOpen   = 202 => false,
    GuiCurrentWindow  = 203 => false,
    GuiWindowCount    = 204 => false,
    GuiWindowCloseAll = 205 => false,

    // Window Event Context
    GuiEventWindow    = 206 => false,
    GuiEventControl   = 207 => false,

    // Window Properties
    GuiWindowSetTitle = 208 => false,
    GuiWindowMove     = 209 => false,
    GuiWindowVisible  = 210 => false,
    GuiWindowFocus    = 211 => false,

    // Automatic Layout
    GuiControlAnchor     = 212 => false,
    GuiControlDock       = 213 => false,
    GuiControlMove       = 214 => false,

    // Control State
    GuiControlSetEnabled = 215 => false,
    GuiControlIsEnabled  = 216 => false,
    GuiControlSetVisible = 217 => false,
    GuiControlIsVisible  = 218 => false,
    GuiControlFocus      = 219 => false,

    // Control Bounds
    GuiControlX          = 220 => false,
    GuiControlY          = 221 => false,
    GuiControlWidth      = 222 => false,
    GuiControlHeight     = 223 => false,

    // Client Area
    GuiClientWidth       = 224 => false,
    GuiClientHeight      = 225 => false,
    GuiLayoutRefresh     = 226 => false,

    // Task State
    TaskIsDone           = 227 => false,
    TaskHasFailed        = 228 => false,
    TaskStatus           = 229 => false,

    // Extended Opcode
    Nop     = 256 => false,
    PushInt = 257 => true,

    // Toolbar
    GuiToolbarAddButton  = 258 => false,
    GuiToolbarSetEnabled = 259 => false,

    // StatusBar
    GuiStatusParts       = 260 => false,
    GuiStatusSetText     = 261 => false,
    GuiStatusGetText     = 262 => false,

    // DatePicker
    GuiDateSet           = 263 => false,
    GuiDateGet           = 264 => false,
    GuiDateSetFormat     = 265 => false,

    // ContextMenu
    GuiContextAddItem    = 266 => false,
    GuiContextShow       = 267 => false,
    GuiContextClear      = 268 => false,

    // ImageBox
    GuiImageLoad         = 269 => false,
    GuiImageClear        = 270 => false,

    // Modal Form
    GuiWindowModal       = 271 => false,
    GuiWindowEndModal    = 272 => false,
    GuiWindowModalResult = 273 => false,

    // Container
    GuiAddChild         = 274 => false,
    GuiRemoveControl    = 275 => false,
    GuiControlExists    = 276 => false,
    GuiControlParent    = 277 => false,

    // ScrollBar
    GuiScrollRange      = 278 => false,
    GuiScrollSet        = 279 => false,
    GuiScrollGet        = 280 => false,

    // Text Editor
    GuiEditSelect       = 281 => false,
    GuiEditAction       = 282 => false,

    // RichTextBox
    GuiRichFormat       = 283 => false,
    GuiRichBackColor    = 284 => false,

    // Mouse / Keyboard Event
    GuiEventX           = 285 => false,
    GuiEventY           = 286 => false,
    GuiEventButton      = 287 => false,
    GuiEventButtons     = 288 => false,
    GuiEventKey         = 289 => false,
    GuiEventScreenX     = 290 => false,
    GuiEventScreenY     = 291 => false,

    // Canvas
    GuiCanvasClear      = 292 => false,
    GuiCanvasLine       = 293 => false,
    GuiCanvasRect       = 294 => false,
    GuiCanvasEllipse    = 295 => false,
    GuiCanvasText       = 296 => false,

    // Splitter
    GuiSplitterBind     = 297 => false,

    // Control Font
    GuiControlFont      = 298 => false,

    StudioReadSource = 299 => false,
    StudioWriteSource = 300 => false,
    StudioCheckFile = 301 => false,
    StudioRunFile = 302 => false,
    GuiBasicHighlight = 303 => false,
    GuiEditorPosition = 304 => false,

    StudioPath = 305 => false,
    StudioPathName = 306 => false,
    StudioProjectFiles = 307 => false,
    GuiTabReset = 308 => false,
    GuiListReset = 309 => false,
    GuiEditorFind = 310 => false,
    GuiEditorReplaceAll = 311 => false,
    GuiEditorIndent = 312 => false,
    GuiEditorLockClose = 313 => false,
    StudioCheckDiagnostics = 314 => false,
    GuiEditorGutter = 315 => false,
    GuiEditorGotoLine = 316 => false,
    GuiEditorLineCount = 317 => false,
    GuiEditorSuggest = 318 => false,
    GuiEditorComplete = 319 => false,
    GuiEditorOutline = 320 => false,
    StudioDebugStart = 321 => false,
    StudioDebugCommand = 322 => false,
    StudioDebugPoll = 323 => false,
    StudioDebugStop = 324 => false,
    GuiEditorCurrentLine = 325 => false,
    GuiComponentDefine = 326 => false,
    GuiComponentAdd = 327 => false,
    GuiComponentLayout = 328 => false,
    GuiComponentOptions = 329 => false,
    GuiComponentItem = 330 => false,
    GuiComponentColumn = 331 => false,
    GuiComponentValue = 332 => false,
    GuiComponentSave = 333 => false,
    GuiComponentLoad = 334 => false,
    GuiComponentDrop = 335 => false,
    GuiComponentMount = 336 => false,
    GuiComponentId = 337 => false,
    GuiComponentWidth = 338 => false,
    GuiComponentHeight = 339 => false,
    GuiComponentDescribe = 340 => false,
    StudioBuildExe = 341 => false,
    StudioInspectExe = 342 => false,
}

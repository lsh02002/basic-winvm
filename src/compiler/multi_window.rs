use super::{Compiler, Op, Token};

pub(super) fn statement_spec(name: &str) -> Option<(Op, usize)> {
    Some(match name {
        "GUIWINDOWOPEN" => (Op::GuiWindowOpen, 4),
        "GUIWINDOWSELECT" => (Op::GuiWindowSelect, 1),
        "GUIWINDOWCLOSE" => (Op::GuiWindowClose, 1),
        "GUIWINDOWCLOSEALL" => (Op::GuiWindowCloseAll, 0),
        "GUIWINDOWSETTITLE" => (Op::GuiWindowSetTitle, 2),
        "GUIWINDOWMOVE" => (Op::GuiWindowMove, 5),
        "GUIWINDOWVISIBLE" => (Op::GuiWindowVisible, 2),
        "GUICONTROLANCHOR" => (Op::GuiControlAnchor, 2),
        "GUICONTROLDOCK" => (Op::GuiControlDock, 2),
        "GUICONTROLMOVE" => (Op::GuiControlMove, 5),
        "GUICONTROLSETENABLED" => (Op::GuiControlSetEnabled, 2),
        "GUICONTROLSETVISIBLE" => (Op::GuiControlSetVisible, 2),
        "GUILAYOUTREFRESH" => (Op::GuiLayoutRefresh, 0),

        "GUITOOLBARADDBUTTON" => (Op::GuiToolbarAddButton, 3),

        "GUITOOLBARSETENABLED" => (Op::GuiToolbarSetEnabled, 3),

        "GUISTATUSPARTS" => (Op::GuiStatusParts, 2),
        "GUISTATUSSETTEXT" => (Op::GuiStatusSetText, 3),

        "GUIDATESET" => (Op::GuiDateSet, 2),
        "GUIDATESETFORMAT" => (Op::GuiDateSetFormat, 2),

        "GUICONTEXTADDITEM" => (Op::GuiContextAddItem, 3),
        "GUICONTEXTCLEAR" => (Op::GuiContextClear, 1),

        "GUIIMAGELOAD" => (Op::GuiImageLoad, 2),
        "GUIIMAGECLEAR" => (Op::GuiImageClear, 1),

        "GUIWINDOWMODAL" => (Op::GuiWindowModal, 2),
        "GUIWINDOWENDMODAL" => (Op::GuiWindowEndModal, 2),

        "GUIADDCHILD" => (Op::GuiAddChild, 8),
        "GUIREMOVECONTROL" => (Op::GuiRemoveControl, 1),

        "GUISCROLLRANGE" => (Op::GuiScrollRange, 3),
        "GUISCROLLSET" => (Op::GuiScrollSet, 2),

        "GUIEDITSELECT" => (Op::GuiEditSelect, 3),
        "GUIEDITACTION" => (Op::GuiEditAction, 2),

        "GUIRICHFORMAT" => (Op::GuiRichFormat, 7),
        "GUIRICHBACKCOLOR" => (Op::GuiRichBackColor, 2),

        "GUICANVASCLEAR" => (Op::GuiCanvasClear, 2),
        "GUICANVASLINE" => (Op::GuiCanvasLine, 7),
        "GUICANVASRECT" => (Op::GuiCanvasRect, 7),
        "GUICANVASELLIPSE" => (Op::GuiCanvasEllipse, 7),
        "GUICANVASTEXT" => (Op::GuiCanvasText, 5),

        "GUISPLITTERBIND" => (Op::GuiSplitterBind, 4),

        "GUICONTROLFONT" => (Op::GuiControlFont, 6),

        "STUDIOWRITESOURCE" => (Op::StudioWriteSource, 2),
        "GUIBASICHIGHLIGHT" => (Op::GuiBasicHighlight, 1),

        "STUDIOPROJECTFILES" => (Op::StudioProjectFiles, 2),
        "GUITABRESET" => (Op::GuiTabReset, 1),
        "GUILISTRESET" => (Op::GuiListReset, 1),
        "GUIEDITORINDENT" => (Op::GuiEditorIndent, 1),
        "GUIEDITORLOCKCLOSE" => (Op::GuiEditorLockClose, 0),

        "GUIEDITORGUTTER" => (Op::GuiEditorGutter, 2),
        "GUIEDITORGOTOLINE" => (Op::GuiEditorGotoLine, 2),
        "GUIEDITORCOMPLETE" => (Op::GuiEditorComplete, 3),
        "GUIEDITOROUTLINE" => (Op::GuiEditorOutline, 2),
        "STUDIODEBUGSTART" => (Op::StudioDebugStart, 2),
        "STUDIODEBUGCOMMAND" => (Op::StudioDebugCommand, 1),
        "STUDIODEBUGSTOP" => (Op::StudioDebugStop, 0),
        "GUICOMPONENTDEFINE" => (Op::GuiComponentDefine, 3),
        "GUICOMPONENTADD" => (Op::GuiComponentAdd, 10),
        "GUICOMPONENTLAYOUT" => (Op::GuiComponentLayout, 4),
        "GUICOMPONENTOPTIONS" => (Op::GuiComponentOptions, 4),
        "GUICOMPONENTITEM" => (Op::GuiComponentItem, 3),
        "GUICOMPONENTCOLUMN" => (Op::GuiComponentColumn, 4),
        "GUICOMPONENTVALUE" => (Op::GuiComponentValue, 3),
        "GUICOMPONENTSAVE" => (Op::GuiComponentSave, 2),
        "GUICOMPONENTLOAD" => (Op::GuiComponentLoad, 2),
        "GUICOMPONENTDROP" => (Op::GuiComponentDrop, 1),
        "GUICOMPONENTMOUNT" => (Op::GuiComponentMount, 5),
        "GUICOMPONENTDESCRIBE" => (Op::GuiComponentDescribe, 2),

        _ => {
            return None;
        }
    })
}

pub(super) fn expression_spec(name: &str) -> Option<(Op, usize)> {
    Some(match name {
        "GUIWINDOWISOPEN" => (Op::GuiWindowIsOpen, 1),
        "GUICURRENTWINDOW" => (Op::GuiCurrentWindow, 0),
        "GUIWINDOWCOUNT" => (Op::GuiWindowCount, 0),

        "GUIEVENTWINDOW" => (Op::GuiEventWindow, 0),
        "GUIEVENTCONTROL" => (Op::GuiEventControl, 0),

        "GUIWINDOWFOCUS" => (Op::GuiWindowFocus, 1),

        "GUICONTROLISENABLED" => (Op::GuiControlIsEnabled, 1),

        "GUICONTROLISVISIBLE" => (Op::GuiControlIsVisible, 1),

        "GUICONTROLFOCUS" => (Op::GuiControlFocus, 1),

        "GUICONTROLX" => (Op::GuiControlX, 1),
        "GUICONTROLY" => (Op::GuiControlY, 1),
        "GUICONTROLWIDTH" => (Op::GuiControlWidth, 1),
        "GUICONTROLHEIGHT" => (Op::GuiControlHeight, 1),

        "GUICLIENTWIDTH" => (Op::GuiClientWidth, 0),
        "GUICLIENTHEIGHT" => (Op::GuiClientHeight, 0),

        "TASKISDONE" => (Op::TaskIsDone, 1),
        "TASKHASFAILED" => (Op::TaskHasFailed, 1),
        "TASKSTATUS" => (Op::TaskStatus, 1),

        "GUISTATUSGETTEXT" => (Op::GuiStatusGetText, 2),
        "GUIDATEGET" => (Op::GuiDateGet, 1),
        "GUICONTEXTSHOW" => (Op::GuiContextShow, 1),
        "GUIWINDOWMODALRESULT" => (Op::GuiWindowModalResult, 1),

        "GUICONTROLEXISTS" => (Op::GuiControlExists, 1),
        "GUICONTROLPARENT" => (Op::GuiControlParent, 1),
        "GUISCROLLGET" => (Op::GuiScrollGet, 1),

        "GUIEVENTX" => (Op::GuiEventX, 0),
        "GUIEVENTY" => (Op::GuiEventY, 0),
        "GUIEVENTBUTTON" => (Op::GuiEventButton, 0),
        "GUIEVENTBUTTONS" => (Op::GuiEventButtons, 0),
        "GUIEVENTKEY" => (Op::GuiEventKey, 0),
        "GUIEVENTSCREENX" => (Op::GuiEventScreenX, 0),
        "GUIEVENTSCREENY" => (Op::GuiEventScreenY, 0),

        "STUDIOREADSOURCE" => (Op::StudioReadSource, 1),
        "STUDIOCHECKFILE" => (Op::StudioCheckFile, 1),
        "STUDIORUNFILE" => (Op::StudioRunFile, 1),
        "GUIEDITORPOSITION" => (Op::GuiEditorPosition, 1),

        "STUDIOPATH" => (Op::StudioPath, 1),
        "STUDIOPATHNAME" => (Op::StudioPathName, 1),
        "GUIEDITORFIND" => (Op::GuiEditorFind, 2),
        "GUIEDITORREPLACEALL" => (Op::GuiEditorReplaceAll, 3),

        "STUDIOCHECKDIAGNOSTICS" => (Op::StudioCheckDiagnostics, 2),
        "GUIEDITORLINECOUNT" => (Op::GuiEditorLineCount, 1),
        "GUIEDITORSUGGEST" => (Op::GuiEditorSuggest, 4),
        "STUDIODEBUGPOLL" => (Op::StudioDebugPoll, 1),
        "STUDIOBUILDEXE" => (Op::StudioBuildExe, 5),
        "STUDIOINSPECTEXE" => (Op::StudioInspectExe, 1),
        "GUIEDITORCURRENTLINE" => (Op::GuiEditorCurrentLine, 1),
        "GUICOMPONENTID" => (Op::GuiComponentId, 3),
        "GUICOMPONENTWIDTH" => (Op::GuiComponentWidth, 1),
        "GUICOMPONENTHEIGHT" => (Op::GuiComponentHeight, 1),

        _ => {
            return None;
        }
    })
}

pub(super) fn is_reserved(name: &str) -> bool {
    statement_spec(name).is_some() || expression_spec(name).is_some()
}

impl Compiler {
    pub(super) fn compile_window_call(&mut self, spec: (Op, usize)) -> Result<(), String> {
        let (opcode, argc) = spec;

        self.expect(Token::LParen)?;

        for i in 0..argc {
            if i != 0 {
                self.expect(Token::Comma)?;
            }

            self.expression(1)?;
        }

        self.expect(Token::RParen)?;

        self.emit(opcode);

        Ok(())
    }
}

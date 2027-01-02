use crate::chunk::{Chunk, Op};
use crate::fileio::{file_number, FileTable};
use crate::graphics::{sprite_layout, Graphics, PutMode, PAGE_COUNT, TEXT_COLS, TEXT_ROWS};
use crate::music::PlayState;
use crate::value::{BasicType, Value};
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    terminal::{disable_raw_mode, enable_raw_mode},
};
use std::collections::VecDeque;
use std::io::IsTerminal;
use std::io::{self, BufRead, Write};
use std::time::Duration;

mod arithmetic;
mod arrays_data;
mod basic_event;
mod call_frame;
mod closure;
mod collection;
mod components;
mod console;
mod container_gui;
mod control_flow;
mod database;
mod debugger;
mod designer_gui;
mod errors;
mod exception;
mod execution;
mod extra_gui;
mod file;
mod functions;
mod graphics;
mod gui;
mod keyboard;
mod layout;
mod memory;
mod multi_window;
mod record;
mod stack;
mod studio;
mod studio_debugger;
mod studio_diagnostics;
mod studio_intellisense;
pub use debugger::run_debug_target;
mod studio_build;
mod studio_project;
mod system;
mod task;

#[cfg(windows)]
mod gui_event;

const MEMORY_SIZE: usize = 1024 * 1024;
const DEFAULT_SEGMENT: u16 = 0x1000;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "Beep"]
    fn win_beep(frequency: u32, duration: u32) -> i32;
}

struct BasicArray {
    lower_bound: usize,
    dimensions: Vec<usize>,
    values: Vec<Value>,
}

struct ErrorFrame {
    line: u32,
    retry: usize,
    next: usize,
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum KeyMode {
    #[default]
    Off,
    On,
    Stop,
}

#[derive(Clone, Copy, Default)]
struct KeyTrap {
    target: Option<usize>,
    mode: KeyMode,
    pending: bool,
    active: bool,
}

struct ReturnFrame {
    ip: usize,
    key: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExceptionPhase {
    Body,
    Catch,
    Finally,
}

struct ExceptionRecord {
    message: String,
    offset: usize,
}

enum PendingExit {
    Normal,
    Exception(ExceptionRecord),
    Return(Option<Value>),
}

struct TryFrame {
    region: usize,
    frame_depth: usize,
    stack_depth: usize,
    phase: ExceptionPhase,
    caught: Option<ExceptionRecord>,
    pending: Option<PendingExit>,
}

struct FnFrame {
    slot: usize,
    return_ip: usize,
    call_site: usize,
    stack_base: usize,
    args: Vec<Value>,
    local_types: Vec<BasicType>,
    result_type: BasicType,
    modern: bool,
    returns_value: bool,
    event_dispatch: Option<EventDispatch>,
}

struct ObjectInstance {
    type_id: u32,
    fields: Vec<Value>,
    event_handlers: std::collections::HashMap<u32, Vec<usize>>,
}

struct EventDispatch {
    handlers: VecDeque<usize>,
    args: Vec<Value>,
    call_site: usize,

    #[cfg(windows)]
    gui_source: Option<(u16, u16)>,
}

pub struct Vm {
    debugger: Option<debugger::Debugger>,
    debug_client: Option<debugger::DebugClient>,
    components: crate::components::Library,
    chunk: Chunk,
    ip: usize,
    instruction_start: usize,
    instruction_starts: Result<Vec<bool>, String>,
    stack: Vec<Value>,
    globals: Vec<Value>,
    print_col: usize,
    trace_enabled: bool,
    raw_mode: bool,
    data_ptr: usize,
    arrays: Vec<Option<BasicArray>>,
    error_handler: Option<usize>,
    error_frame: Option<ErrorFrame>,
    return_stack: Vec<ReturnFrame>,
    key_traps: [KeyTrap; 20],
    key_queue: VecDeque<KeyEvent>,
    rng_state: u32,
    screen_row: usize,
    last_error_code: u32,
    last_error_line: u32,
    fn_stack: Vec<FnFrame>,
    fn_defined: Vec<Option<usize>>,
    graphics: Option<Graphics>,
    text_width: usize,
    key_labels: bool,
    custom_keys: [Option<u8>; 6],
    files: FileTable,
    memory: Vec<u8>,
    memory_segment: u16,
    clock_offset: f64,
    music: PlayState,
    objects: Vec<ObjectInstance>,
    object_cells: usize,
    collections: Vec<collection::Collection>,
    try_stack: Vec<TryFrame>,
    propagating_exception: Option<ExceptionRecord>,
    tasks: Vec<task::TaskState>,
    active_task: usize,
    task_resume_error: Option<(usize, String)>,
    task_cursor: usize,

    #[cfg(windows)]
    task_slice: u32,

    #[cfg(windows)]
    gui_task_turn: bool,
    gui: crate::gui::GuiRuntime,

    #[cfg(windows)]
    gui_handlers: std::collections::HashMap<(u16, u16, crate::gui::GuiEventKind), Vec<usize>>,
    #[cfg(windows)]
    gui_active_id: u16,
    #[cfg(windows)]
    gui_event_cursor: u16,
    #[cfg(windows)]
    gui_windows: std::collections::BTreeMap<u16, crate::gui::GuiRuntime>,

    db: crate::database::DbRuntime,

    // Modal Window ID -> Owner Window ID
    #[cfg(windows)]
    modal_links: std::collections::BTreeMap<u16, u16>,
    // Modal Window ID -> Result
    #[cfg(windows)]
    modal_results: std::collections::HashMap<u16, i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmStatus {
    Running,
    Stopped,
    Halted,
    SystemExit,
}

impl Drop for Vm {
    fn drop(&mut self) {
        let _ = self.leave_raw_mode();
    }
}

impl BasicArray {
    fn offset(&self, indices: &[usize]) -> Result<usize, String> {
        if indices.len() != self.dimensions.len() {
            return Err("wrong number of subscripts".into());
        }

        let mut offset = 0;

        for (&index, &size) in indices.iter().zip(self.dimensions.iter()) {
            let index = index
                .checked_sub(self.lower_bound)
                .ok_or("subscript out of range")?;

            if index >= size {
                return Err("subscript out of range".into());
            }

            offset = offset * size + index;
        }

        Ok(offset)
    }
}

impl Vm {
    pub fn new(chunk: &Chunk) -> Self {
        Self {
            debugger: None,
            debug_client: None,
            components: crate::components::Library::default(),
            chunk: chunk.clone(),
            ip: 0,
            instruction_start: 0,
            instruction_starts: chunk.instruction_starts(),
            stack: Vec::new(),
            globals: chunk
                .globals
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let kind = chunk
                        .global_type(index)
                        .unwrap_or_else(|| BasicType::stored(name));

                    kind.default_value()
                })
                .collect(),
            print_col: 0,
            trace_enabled: false,
            raw_mode: false,
            data_ptr: 0,
            arrays: (0..chunk.arrays.len()).map(|_| None).collect(),
            error_handler: None,
            error_frame: None,
            return_stack: Vec::new(),
            key_traps: [KeyTrap::default(); 20],
            key_queue: VecDeque::new(),
            rng_state: 0x50000,
            screen_row: 1,
            last_error_code: 0,
            last_error_line: 0,
            fn_stack: Vec::new(),
            fn_defined: {
                let mut definitions = vec![None; chunk.function_names.len()];
                for (index, function) in chunk.functions.iter().enumerate() {
                    if function.modern {
                        definitions[function.slot] = Some(index);
                    }
                }
                definitions
            },
            graphics: None,
            text_width: 80,
            key_labels: false,
            custom_keys: [None; 6],
            files: FileTable::default(),
            memory: vec![0; MEMORY_SIZE],
            memory_segment: DEFAULT_SEGMENT,
            clock_offset: 0.0,
            music: PlayState::default(),
            objects: Vec::new(),
            object_cells: 0,
            collections: Vec::new(),
            try_stack: Vec::new(),
            propagating_exception: None,
            tasks: vec![task::TaskState::Running],
            active_task: 0,
            task_resume_error: None,
            task_cursor: 0,

            #[cfg(windows)]
            task_slice: 0,
            #[cfg(windows)]
            gui_task_turn: true,

            gui: crate::gui::GuiRuntime::default(),

            #[cfg(windows)]
            gui_handlers: std::collections::HashMap::new(),
            #[cfg(windows)]
            gui_active_id: 0,
            #[cfg(windows)]
            gui_event_cursor: 0,
            #[cfg(windows)]
            gui_windows: std::collections::BTreeMap::new(),

            db: crate::database::DbRuntime::default(),

            #[cfg(windows)]
            modal_links: std::collections::BTreeMap::new(),
            #[cfg(windows)]
            modal_results: std::collections::HashMap::new(),
        }
    }
}

fn bool_num(value: bool) -> f64 {
    if value {
        -1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;

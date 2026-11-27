//! Pure D3D12.X thin command-list state machine.

/// Pure D3D12.X GPU command recorded into a [`ThinCommandList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuCmd {
    /// Bind pipeline by BLAKE3/numeric key.
    SetPipeline(u64),
    /// Dispatch compute workgroups `[x, y, z]`.
    Dispatch([u32; 3]),
    /// Dispatch mesh shader workgroups `[x, y, z]`.
    DispatchMesh([u32; 3]),
    /// Draw instanced geometry `(vertex_count, instance_count)`.
    DrawInstanced(u32, u32),
    /// Indirect draw/dispatch reading arguments from GPU memory (`in_place` = constants heap).
    ExecuteIndirect {
        /// Guest virtual address of the indirect argument buffer.
        args_va: u64,
        /// Optional guest virtual address of the indirect count buffer.
        count_va: Option<u64>,
        /// True when arguments sit in in-place constants memory written by prior compute.
        in_place: bool,
    },
    /// Compute-to-indirect memory barrier isolating in-place argument reads.
    IndirectBarrier,
}

/// Pure, lightweight D3D12.X command list recorder with explicit open/closed state.
#[derive(Debug, Default)]
pub struct ThinCommandList {
    cmds: Vec<GpuCmd>,
    closed: bool,
}

impl ThinCommandList {
    /// Creates a new open command list.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cmds: Vec::new(),
            closed: false,
        }
    }

    /// Appends a command if the list is open; returns `false` if already closed.
    pub fn record(&mut self, cmd: GpuCmd) -> bool {
        if self.closed {
            return false;
        }
        self.cmds.push(cmd);
        true
    }

    /// Closes the command list and returns its recorded commands.
    #[must_use]
    pub fn close(&mut self) -> &[GpuCmd] {
        self.closed = true;
        &self.cmds
    }

    /// Resets the command list back to open and empty.
    pub fn reset(&mut self) {
        self.cmds.clear();
        self.closed = false;
    }
}

/// Inserts [`GpuCmd::IndirectBarrier`] immediately before every in-place
/// [`GpuCmd::ExecuteIndirect`] preceded by compute writes, preventing pop-in
/// and lighting flicker caused by stale indirect arguments.
#[must_use]
pub fn plan_indirect_ordering(cmds: &[GpuCmd]) -> Vec<GpuCmd> {
    let mut out = Vec::with_capacity(cmds.len());
    let mut dirty_compute = false;
    for cmd in cmds {
        match *cmd {
            GpuCmd::Dispatch(_) | GpuCmd::DispatchMesh(_) => {
                dirty_compute = true;
                out.push(cmd.clone());
            }
            GpuCmd::ExecuteIndirect { in_place: true, .. } if dirty_compute => {
                out.push(GpuCmd::IndirectBarrier);
                dirty_compute = false;
                out.push(cmd.clone());
            }
            GpuCmd::IndirectBarrier => {
                dirty_compute = false;
                out.push(GpuCmd::IndirectBarrier);
            }
            _ => out.push(cmd.clone()),
        }
    }
    out
}

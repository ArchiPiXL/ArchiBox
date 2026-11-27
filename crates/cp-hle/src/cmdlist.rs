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

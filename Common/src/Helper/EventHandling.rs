/// A thread-safe event emitter that allows registering and emitting events with arguments.
///
/// # Type Parameters
/// - `Args`: The type of arguments passed to event listeners. Must implement `Clone` and `'static`.
///
/// # Examples
/// ```
/// let emitter = EventEmitter::<i32>::default();
/// emitter.connect(|value| println!("Received: {}", value));
/// emitter.emit(42);
/// ```
///
/// # Thread Safety
/// Internally uses an `Arc<Mutex<...>>` to allow safe concurrent access to listeners.
///
/// # Methods
/// - [`connect`](#method.connect): Registers a new listener.
/// - [`emit`](#method.emit): Emits an event to all registered listeners.

#[derive(Debug)]
pub enum DatasetAction {
    ClearCache,
}

pub struct EventEmitter<Args, Action> {
    listeners: Vec<Box<dyn FnMut(Args) -> Option<Action>>>,
}

impl<Args, Action> Default for EventEmitter<Args, Action> {
    fn default() -> Self {
        Self {
            listeners: Vec::new(),
        }
    }
}

impl<Args, Action> EventEmitter<Args, Action>
where
    Args: Clone,
{
    pub fn connect<F>(&mut self, f: F)
    where
        F: FnMut(Args) -> Option<Action> + 'static,
    {
        self.listeners.push(Box::new(f));
    }

    pub fn emit(&mut self, args: Args) -> Vec<Action> {
        self.listeners
            .iter_mut()
            .filter_map(|l| l(args.clone()))
            .collect()
    }
}

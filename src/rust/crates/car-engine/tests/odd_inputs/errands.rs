//! The store in this world refuses every errand guard. After eight entries
//! the engine must call the body with false without asking the store again.
use super::world::Script;
use car_machine::json::Value;
use car_policy::plug::{
    Answer, Errand, Guarded, Guards, Hook, HookFailed, Plug, Point, ResidentQuestion, View,
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Paused(Arc<Mutex<Vec<Result<Value, HookFailed>>>>);

impl Plug for Paused {
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(point == Point::Resident)
    }
    fn resident_question(&self, _: ResidentQuestion<'_>) -> Hook<Box<dyn Errand>> {
        Ok(Answer::Is(Box::new(self.clone())))
    }
}

impl Errand for Paused {
    fn run(&self, _: &dyn View, guards: &mut Guards<'_>) -> Result<Value, HookFailed> {
        for _ in 0..2 {
            for _ in 0..5 {
                let reply = guards(&mut |permitted| Value::Bool(permitted));
                self.0.lock().unwrap().push(reply);
            }
        }
        Ok(Value::Null)
    }
}

#[test]
fn eight_store_entries_then_false_without_another_read() {
    let mut engine = Script::default().engine();
    let plug = Paused::default();
    engine.plug = Arc::new(Guarded::new(Box::new(plug.clone())));
    engine.tick().unwrap();
    let mut expected = vec![Err(HookFailed); 8];
    expected.extend([Ok(Value::Bool(false)), Ok(Value::Bool(false))]);
    assert_eq!(*plug.0.lock().unwrap(), expected);
}

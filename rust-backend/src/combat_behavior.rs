//! Stateful behavior-tree combinators matching the game's battle AI scheduler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Success,
    Fail,
    Wait,
}
#[derive(Clone, Copy)]
pub enum Policy {
    FailOnOne,
    FailOnAll,
}
pub enum Node {
    Leaf(String),
    Condition(String),
    Sequence {
        children: Vec<Node>,
        index: usize,
    },
    Select {
        children: Vec<Node>,
        index: usize,
    },
    Parallel {
        children: Vec<Node>,
        policy: Policy,
        waiting: Vec<usize>,
        success: usize,
        fail: usize,
    },
    Loop {
        child: Box<Node>,
        condition: String,
    },
}
impl Node {
    pub fn sequence(children: Vec<Node>) -> Self {
        Self::Sequence { children, index: 0 }
    }
    pub fn select(children: Vec<Node>) -> Self {
        Self::Select { children, index: 0 }
    }
    pub fn parallel(children: Vec<Node>, policy: Policy) -> Self {
        Self::Parallel {
            children,
            policy,
            waiting: Vec::new(),
            success: 0,
            fail: 0,
        }
    }
    pub fn tick(
        &mut self,
        leaf: &mut impl FnMut(&str) -> Status,
        condition: &mut impl FnMut(&str) -> bool,
    ) -> Status {
        match self {
            Self::Leaf(id) => leaf(id),
            Self::Condition(id) => {
                if condition(id) {
                    Status::Success
                } else {
                    Status::Fail
                }
            }
            Self::Sequence { children, index } => {
                if children.is_empty() {
                    return Status::Success;
                }
                if *index >= children.len() {
                    *index = 0
                }
                while *index < children.len() {
                    let value = children[*index].tick(leaf, condition);
                    if value != Status::Success {
                        if value != Status::Wait {
                            *index = 0
                        }
                        return value;
                    }
                    *index += 1;
                }
                *index = 0;
                Status::Success
            }
            Self::Select { children, index } => {
                if children.is_empty() {
                    return Status::Success;
                }
                if *index >= children.len() {
                    *index = 0
                }
                while *index < children.len() {
                    let value = children[*index].tick(leaf, condition);
                    if value == Status::Success {
                        *index = 0;
                        return value;
                    }
                    if value == Status::Wait {
                        return value;
                    }
                    *index += 1;
                }
                *index = 0;
                Status::Fail
            }
            Self::Parallel {
                children,
                policy,
                waiting,
                success,
                fail,
            } => {
                if children.is_empty() {
                    return Status::Success;
                }
                let active = if waiting.is_empty() {
                    (0..children.len()).collect::<Vec<_>>()
                } else {
                    waiting.clone()
                };
                let mut next = Vec::new();
                for idx in active {
                    match children[idx].tick(leaf, condition) {
                        Status::Success => *success += 1,
                        Status::Fail => *fail += 1,
                        Status::Wait => next.push(idx),
                    }
                }
                if !next.is_empty() {
                    *waiting = next;
                    return Status::Wait;
                }
                let out = match policy {
                    Policy::FailOnOne => {
                        if *fail > 0 {
                            Status::Fail
                        } else {
                            Status::Success
                        }
                    }
                    Policy::FailOnAll => {
                        if *success > 0 {
                            Status::Success
                        } else {
                            Status::Fail
                        }
                    }
                };
                waiting.clear();
                *success = 0;
                *fail = 0;
                out
            }
            Self::Loop {
                child,
                condition: id,
            } => {
                let status = child.tick(leaf, condition);
                if status != Status::Success {
                    return status;
                }
                if condition(id) {
                    Status::Wait
                } else {
                    Status::Success
                }
            }
        }
    }
}

/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Background operations backed by guest threads.

use super::NSUInteger;
use crate::mem::{ConstPtr, MutVoidPtr};
use crate::objc::{id, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr, SEL};
use crate::{msg, msg_class};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OperationState {
    Ready,
    Queued,
    Executing,
    Finished,
}

struct Operation {
    invocation: id,
    state: OperationState,
}
impl HostObject for Operation {}

#[derive(Default)]
struct OperationQueue {
    pending: VecDeque<id>,
    worker_active: bool,
}
impl HostObject for OperationQueue {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSOperation: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let operation = Operation { invocation: nil, state: OperationState::Ready };
    env.objc.alloc_object(this, Box::new(operation), &mut env.mem)
}

- (())start {
    let state = &mut env.objc.borrow_mut::<Operation>(this).state;
    assert!(matches!(*state, OperationState::Ready | OperationState::Queued));
    *state = OperationState::Executing;
    () = msg![env; this main];
    env.objc.borrow_mut::<Operation>(this).state = OperationState::Finished;
}

- (())main {}

- (())dealloc {
    let invocation = env.objc.borrow::<Operation>(this).invocation;
    release(env, invocation);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

@implementation NSInvocationOperation: NSOperation

- (id)initWithTarget:(id)target selector:(SEL)selector object:(id)object {
    let responds: bool = msg![env; target respondsToSelector:selector];
    if !responds {
        release(env, this);
        return nil;
    }

    let types = *env.objc.object_get_method_signature(&env.mem, target, selector)
        .expect("NSInvocationOperation requires a guest method signature");
    let signature: id = msg_class![env; NSMethodSignature signatureWithObjCTypes:types];
    let count: NSUInteger = msg![env; signature numberOfArguments];
    assert!((2..=3).contains(&count), "Unsupported NSInvocationOperation argument count");
    let invocation: id = msg_class![env; NSInvocation invocationWithMethodSignature:signature];
    () = msg![env; invocation setTarget:target];
    () = msg![env; invocation setSelector:selector];
    if count == 3 {
        let ty: ConstPtr<u8> = msg![env; signature getArgumentTypeAtIndex:2u32];
        assert_eq!(env.mem.cstr_at_utf8(ty).unwrap(), "@");
        let argument: MutVoidPtr = env.mem.alloc_and_write(object).cast();
        () = msg![env; invocation setArgument:argument atIndex:2i32];
        env.mem.free(argument.cast());
    }
    () = msg![env; invocation retainArguments];
    retain(env, invocation);
    env.objc.borrow_mut::<Operation>(this).invocation = invocation;
    this
}

- (())main {
    let invocation = env.objc.borrow::<Operation>(this).invocation;
    msg![env; invocation invoke]
}

@end

@implementation NSOperationQueue: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<OperationQueue>::default(), &mut env.mem)
}

- (())addOperation:(id)operation {
    let state = &mut env.objc.borrow_mut::<Operation>(operation).state;
    assert_eq!(*state, OperationState::Ready);
    *state = OperationState::Queued;
    retain(env, operation);
    let queue = env.objc.borrow_mut::<OperationQueue>(this);
    queue.pending.push_back(operation);
    // Keep at most one worker alive per queue on low-memory devices.
    if !queue.worker_active {
        queue.worker_active = true;
        let selector = env.objc.lookup_selector("_touchHLE_runOperations:").unwrap();
        () = msg_class![env; NSThread detachNewThreadSelector:selector toTarget:this withObject:nil];
    }
}

- (())_touchHLE_runOperations:(id)_unused {
    while let Some(operation) = env.objc.borrow_mut::<OperationQueue>(this).pending.pop_front() {
        let pool: id = msg_class![env; NSAutoreleasePool new];
        () = msg![env; operation start];
        release(env, operation);
        () = msg![env; pool drain];
    }
    env.objc.borrow_mut::<OperationQueue>(this).worker_active = false;
}

@end

};

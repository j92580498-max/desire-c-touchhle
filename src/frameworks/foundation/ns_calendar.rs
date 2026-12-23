/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Gregorian calendar day arithmetic in the guest's UTC timezone.

use super::{ns_string, NSInteger, NSTimeInterval, NSUInteger};
use crate::dyld::{ConstantExports, HostConstant};
use crate::objc::{id, msg, nil, objc_classes, release, ClassExports, HostObject, NSZonePtr};

const GREGORIAN: &str = "gregorian";

pub const CONSTANTS: ConstantExports =
    &[("_NSGregorianCalendar", HostConstant::NSString(GREGORIAN))];

#[derive(Default)]
struct DateComponents {
    day: Option<NSInteger>,
}
impl HostObject for DateComponents {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSDateComponents: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<DateComponents>::default(), &mut env.mem)
}

- (NSInteger)day {
    env.objc.borrow::<DateComponents>(this).day.unwrap_or(NSInteger::MAX)
}

- (())setDay:(NSInteger)day {
    env.objc.borrow_mut::<DateComponents>(this).day = (day != NSInteger::MAX).then_some(day);
}

@end

@implementation NSCalendar: NSObject

- (id)initWithCalendarIdentifier:(id)identifier {
    if identifier == nil || ns_string::to_rust_string(env, identifier) != GREGORIAN {
        release(env, this);
        return nil;
    }
    this
}

- (id)dateByAddingComponents:(id)components toDate:(id)date options:(NSUInteger)options {
    assert_eq!(options, 0, "Unsupported NSCalendar arithmetic options");
    let days = env.objc.borrow::<DateComponents>(components).day.unwrap_or(0);
    let seconds: NSTimeInterval = f64::from(days) * 86_400.0;
    msg![env; date dateByAddingTimeInterval:seconds]
}

@end

};

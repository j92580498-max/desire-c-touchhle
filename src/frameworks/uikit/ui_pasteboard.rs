/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIPasteboard`.

use crate::frameworks::foundation::{ns_data, ns_string, NSUInteger};
use crate::fs::GuestPathBuf;
use crate::objc::{autorelease, id, msg, msg_class, nil, objc_classes, ClassExports, HostObject};
use crate::Environment;
use plist::{Dictionary, Value};
use std::collections::HashMap;
use std::io::Cursor;

const UTF8_PLAIN_TEXT: &str = "public.utf8-plain-text";

#[derive(Default)]
pub struct State {
    named: HashMap<String, id>,
}

struct Pasteboard {
    name: String,
    persistent: bool,
    item: Dictionary,
}

impl HostObject for Pasteboard {}

fn storage_path(env: &Environment) -> GuestPathBuf {
    env.fs
        .home_directory()
        .join("Library")
        .join("Preferences")
        .join("touchHLE-Pasteboards.plist")
}

fn read_pasteboards(env: &Environment) -> Dictionary {
    env.fs
        .read(storage_path(env))
        .ok()
        .and_then(|bytes| Value::from_reader(Cursor::new(bytes)).ok())
        .and_then(Value::into_dictionary)
        .unwrap_or_default()
}

fn save_pasteboard(env: &mut Environment, board: id) {
    let pasteboard = env.objc.borrow::<Pasteboard>(board);
    let mut saved = read_pasteboards(env);
    if pasteboard.persistent {
        saved.insert(
            pasteboard.name.clone(),
            Value::Dictionary(pasteboard.item.clone()),
        );
    } else {
        saved.remove(&pasteboard.name);
    }

    let path = storage_path(env);
    let tmp = env
        .fs
        .home_directory()
        .join("Library")
        .join("Preferences")
        .join("touchHLE-Pasteboards.plist.tmp");
    let mut bytes = Vec::new();
    if Value::Dictionary(saved).to_writer_binary(&mut bytes).is_err()
        || env.fs.write(&tmp, &bytes).is_err()
        || env.fs.rename(&tmp, &path).is_err()
    {
        log!("Could not save named pasteboards for this app");
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIPasteboard: NSObject

+ (id)pasteboardWithName:(id)name create:(bool)create {
    let name = if name == nil {
        uuid::Uuid::new_v4().to_string()
    } else {
        ns_string::to_rust_string(env, name).into_owned()
    };
    if let Some(&board) = env.framework_state.uikit.ui_pasteboard.named.get(&name) {
        return board;
    }

    let saved = read_pasteboards(env).remove(&name).and_then(Value::into_dictionary);
    if !create && saved.is_none() {
        return nil;
    }
    let board = env.objc.alloc_object(this, Box::new(Pasteboard {
        name: name.clone(),
        persistent: saved.is_some(),
        item: saved.unwrap_or_default(),
    }), &mut env.mem);
    env.framework_state.uikit.ui_pasteboard.named.insert(name, board);
    board
}

- (id)name {
    let name = env.objc.borrow::<Pasteboard>(this).name.clone();
    let name = ns_string::from_rust_string(env, name);
    autorelease(env, name)
}

- (bool)isPersistent {
    env.objc.borrow::<Pasteboard>(this).persistent
}

- (())setPersistent:(bool)persistent {
    let board = env.objc.borrow_mut::<Pasteboard>(this);
    if board.persistent != persistent {
        board.persistent = persistent;
        save_pasteboard(env, this);
    }
}

- (id)string {
    let board = env.objc.borrow::<Pasteboard>(this);
    let Some(text) = board.item.get(UTF8_PLAIN_TEXT)
        .and_then(Value::as_data)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .map(str::to_owned) else {
        return nil;
    };
    let text = ns_string::from_rust_string(env, text);
    autorelease(env, text)
}

- (())setString:(id)string {
    let bytes = (string != nil)
        .then(|| ns_string::to_rust_string(env, string).as_bytes().to_vec());
    let board = env.objc.borrow_mut::<Pasteboard>(this);
    board.item.clear();
    if let Some(bytes) = bytes {
        board.item.insert(UTF8_PLAIN_TEXT.to_string(), Value::Data(bytes));
    }
    if board.persistent {
        save_pasteboard(env, this);
    }
}

- (id)dataForPasteboardType:(id)data_type {
    let data_type = ns_string::to_rust_string(env, data_type);
    let board = env.objc.borrow::<Pasteboard>(this);
    let Some(bytes) = board.item.get(data_type.as_ref()).and_then(Value::as_data) else {
        return nil;
    };
    if bytes.is_empty() {
        return msg_class![env; NSData data];
    }
    let length = NSUInteger::try_from(bytes.len()).unwrap();
    let ptr = env.mem.alloc(length);
    env.mem.bytes_at_mut(ptr.cast(), length).copy_from_slice(bytes);
    msg_class![env; NSData dataWithBytesNoCopy:ptr length:length]
}

- (())setData:(id)data forPasteboardType:(id)data_type {
    let data_type = ns_string::to_rust_string(env, data_type).into_owned();
    let length: NSUInteger = msg![env; data length];
    let bytes = if length == 0 {
        Vec::new()
    } else {
        ns_data::to_rust_slice(env, data).to_vec()
    };
    let board = env.objc.borrow_mut::<Pasteboard>(this);
    board.item.clear();
    if data != nil {
        board.item.insert(data_type, Value::Data(bytes));
    }
    if board.persistent {
        save_pasteboard(env, this);
    }
}

@end

};

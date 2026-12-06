import 'dart:ffi';

import 'package:ffi/ffi.dart' as ffi;

class TrackingAllocator implements Allocator {
  final live = <int, int>{};
  int? failAfter;

  /// What each freed block held at the moment it was freed.
  final freed = <List<int>>[];

  @override
  Pointer<T> allocate<T extends NativeType>(int byteCount, {int? alignment}) {
    if (failAfter == 0) throw StateError('injected allocation failure');
    if (failAfter != null) failAfter = failAfter! - 1;
    final pointer = ffi.calloc.allocate<T>(byteCount, alignment: alignment);
    live[pointer.address] = byteCount;
    return pointer;
  }

  @override
  void free(Pointer<NativeType> pointer) {
    final byteCount = live.remove(pointer.address);
    if (byteCount == null) {
      throw StateError('free of untracked pointer');
    }
    freed.add(List.of(pointer.cast<Uint8>().asTypedList(byteCount)));
    ffi.calloc.free(pointer);
  }

  void reset() {
    failAfter = null;
    freed.clear();
    for (final address in live.keys.toList()) {
      free(Pointer<Void>.fromAddress(address));
    }
  }
}

final calloc = TrackingAllocator();

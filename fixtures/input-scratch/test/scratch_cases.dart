import 'dart:typed_data';

import 'package:test/test.dart';

import '../input_scratch.dart';
import 'tracking_allocator.dart' as tracker;

void main() {
  ensureInitialized();
  tearDown(tracker.calloc.reset);

  test(
    'owned and optional inputs release scratch after native consumption',
    () {
      for (var i = 0; i < 100; i++) {
        expect(ownedLen(value: Uint8List.fromList([1, 2, 3])), 3);
        expect(ownedLen(value: Uint8List(0)), 0);
        expect(optionalLen(value: 'x' * 64), 64);
        expect(optionalLen(value: ''), 0);
        expect(optionalLen(value: null), 0);
        expect(tracker.calloc.live, isEmpty);
      }
    },
  );

  test('scratch cleanup preserves the copied RustBuffer', () {
    final input = Uint8List.fromList([1, 2, 3]);
    final buffer = toRustBuffer(input);
    try {
      expect(tracker.calloc.live, isEmpty);
      expect(input, [1, 2, 3], reason: "the caller's list is left alone");
      input[0] = 99;
      expect(buffer.asUint8List(), [1, 2, 3]);
    } finally {
      buffer.free();
    }
    expect(tracker.calloc.live, isEmpty);
  });

  test('scratch is zeroed before it goes back to the native heap', () {
    // Arguments are often secrets (passwords, keys); the native copy must not
    // be returned to the C heap with them still in it.
    final secret = List.generate(29, (i) => 0xA0 + i);
    final text = 'correct horse battery staple';
    expect(ownedLen(value: Uint8List.fromList(secret)), secret.length);
    expect(optionalLen(value: text), text.length);
    expect(tracker.calloc.live, isEmpty);
    expect(tracker.calloc.freed, isNotEmpty);
    for (final block in tracker.calloc.freed) {
      expect(_contains(block, secret), isFalse);
      expect(_contains(block, text.codeUnits), isFalse);
    }
  });

  test('lowered serializations are zeroed after the copy', () {
    final scratch = Uint8List.fromList([7, 8, 9]);
    final buffer = toRustBufferAndWipe(scratch);
    try {
      expect(scratch, [0, 0, 0]);
      expect(buffer.asUint8List(), [7, 8, 9]);
    } finally {
      buffer.free();
    }
    expect(tracker.calloc.live, isEmpty);
  });

  for (final optional in [false, true]) {
    for (var failAt = 0; failAt < 3; failAt++) {
      test(
        'partial allocation failure releases scratch: optional=$optional, allocation=$failAt',
        () {
          // Payload, ForeignBytes, and RustCallStatus are allocated in that order.
          tracker.calloc.failAfter = failAt;
          try {
            expect(
              () => optional
                  ? FfiConverterOptionalString.lower('x' * 64)
                  : toRustBuffer(Uint8List(64)),
              throwsStateError,
            );
          } finally {
            tracker.calloc.failAfter = null;
          }
          expect(tracker.calloc.live, isEmpty);
        },
      );
    }
  }

  test('optional serialization failure retains no native scratch', () {
    expect(() => optionalSmall(value: 256), throwsArgumentError);
    expect(tracker.calloc.live, isEmpty);
  });
}

bool _contains(List<int> haystack, List<int> needle) {
  for (var i = 0; i + needle.length <= haystack.length; i++) {
    var j = 0;
    while (j < needle.length && haystack[i + j] == needle[j]) {
      j++;
    }
    if (j == needle.length) return true;
  }
  return false;
}

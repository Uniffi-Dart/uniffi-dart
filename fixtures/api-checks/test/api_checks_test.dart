import 'package:test/test.dart';

import '../api_checks.dart';

final isChecksumMismatch = isA<UniffiInternalError>().having(
  (e) => e.panicMessage,
  'panicMessage',
  'UniFFI API checksum mismatch',
);

void main() {
  test('every call into a mismatched library is rejected', () {
    expect(() => calls(), throwsA(isChecksumMismatch));
    expect(() => add(a: 1, b: 2, c: 3), throwsA(isChecksumMismatch));
  });

  test('a failed check is not remembered as success', () {
    for (var i = 0; i < 3; i++) {
      expect(() => ensureInitialized(), throwsA(isChecksumMismatch));
      expect(() => calls(), throwsA(isChecksumMismatch));
    }
  });
}

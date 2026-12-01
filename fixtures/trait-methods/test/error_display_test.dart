import 'package:test/test.dart';

import '../trait_methods.dart';

T thrown<T>(void Function() call) {
  try {
    call();
  } catch (error) {
    return error as T;
  }
  throw StateError('Expected the Rust call to throw');
}

void main() {
  test('debug helper avoids every exported field name', () {
    final error = thrown<DebugFieldException>(failWithDebugFields);
    expect((error as DetailDebugFieldException).debugString, 'first');
    expect(error.debugString1, 'second');
    expect(error.debugString2(), contains('debug_string: "first"'));
  });
  test('return-only flat errors are not lifted back into Rust', () {
    final error = thrown<FlatLegacyException>(failWithFlatLegacy);
    expect(error, FlatLegacyException.missing);
    expect(error.toString(), 'FlatLegacyException.missing');
  });
  test('Rust Display for a unit variant in a data-carrying error', () {
    final error = thrown<MessageException>(
      () => failWithMessage(message: null),
    );
    expect(
      error.toString(),
      'foreign utxo missing witness_utxo or non_witness_utxo',
    );
    expect(error.debugString(), 'MissingUtxo');
  });
  test('Rust Display preserves contextual Unicode and punctuation', () {
    const message = '雪: café \$amount \"quoted\"';
    final error = thrown<MessageException>(
      () => failWithMessage(message: message),
    );
    expect(error.toString(), 'failed to convert input: $message');
    expect(error.debugString(), contains('InputConversion'));
    expect((error as InputConversionMessageException).message, message);
    for (var i = 0; i < 100; i++) {
      expect(error.toString(), 'failed to convert input: $message');
    }
  });
  test('Dart-constructed errors use Rust Display too', () {
    expect(
      InputConversionMessageException('from Dart').toString(),
      'failed to convert input: from Dart',
    );
  });
  test('unit-only rich error Display and Debug', () {
    final error = thrown<UnitMessageException>(failWithUnitMessage);
    expect(error.toString(), 'the requested item does not exist');
    expect(error.debugString(), 'Missing');
    expect(
      DeniedUnitMessageException().toString(),
      'the operation is not permitted',
    );
  });
  test('Debug-only export retains the local toString fallback', () {
    final error = thrown<DebugOnlyException>(failWithDebugOnly);
    expect(error.toString(), 'DetailDebugOnlyException(7)');
    expect(error.debugString(), 'Detail { code: 7 }');
  });
  test('errors without exported traits retain their representation', () {
    final error = thrown<LocalMessageException>(failWithLocalMessage);
    expect(error.toString(), 'DetailLocalMessageException(8)');
  });
  test('formatting reaches Rust while the error can be lowered', () {
    final error = thrown<FragileException>(() => failWithFragile(code: 7));
    expect(error.toString(), 'code 7');
    expect(error.debugString(), 'Code(7)');
  });
  test('formatting falls back when a field is out of range', () {
    final error = CodeFragileException(300);
    expect(error.toString(), 'CodeFragileException(300)');
    expect('$error', 'CodeFragileException(300)');
    expect(error.debugString(), 'CodeFragileException(300)');
  });
  test('formatting falls back when Rust panics', () {
    final error = thrown<FragileException>(() => failWithFragile(code: 13));
    expect(error.toString(), 'CodeFragileException(13)');
    expect(error.debugString(), 'CodeFragileException(13)');
  });
  test('formatting falls back when an object field is disposed', () {
    final token = Token();
    final error = TokenFragileException(token);
    expect(error.toString(), 'token');
    expect(error.debugString(), 'Token');
    token.dispose();
    expect(error.toString(), "TokenFragileException(Instance of 'Token')");
    expect(error.debugString(), "TokenFragileException(Instance of 'Token')");
  });
  test('formatting falls back when a field cannot be lifted by Rust', () {
    final error = WrappedFragileException(FlatLegacyException.missing);
    expect(
      error.toString(),
      'WrappedFragileException(FlatLegacyException.missing)',
    );
    expect(
      error.debugString(),
      'WrappedFragileException(FlatLegacyException.missing)',
    );
  });
  test('formatting survives a field whose own toString throws', () {
    final object = ProcTraitMethods(val: 'yo');
    final error = DescribedFragileException(object);
    expect(error.toString(), 'described ProcTraitMethods(yo)');
    expect(
      error.debugString(),
      'Described(ProcTraitMethods { val: "yo" })',
    );
    object.dispose();
    expect(() => object.toString(), throwsStateError);
    expect(error.toString(), 'DescribedFragileException');
    expect(error.debugString(), 'DescribedFragileException');
  });
}

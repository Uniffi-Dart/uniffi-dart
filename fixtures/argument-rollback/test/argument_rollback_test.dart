import 'dart:io';

import 'package:test/test.dart';

void main() {
  test('argument ownership balances on success and failure', () async {
    // Run a child suite in an isolated copy of this package with an
    // instrumented allocator. The child's build hooks replace the native
    // library, so it must not share this run's package directory: the other
    // suites of this run keep that library loaded.
    final work = Directory.systemTemp.createTempSync('argument_rollback');
    try {
      await _copyPackage(Directory.current, work);
      final pubGet = await Process.run(Platform.resolvedExecutable, [
        'pub',
        'get',
        '--offline',
      ], workingDirectory: work.path);
      print(pubGet.stdout);
      print(pubGet.stderr);
      expect(pubGet.exitCode, 0);
      for (final name in ['argument_rollback.dart', 'uniffi_runtime.dart']) {
        final file = File('${work.path}/$name');
        final source = file.readAsStringSync();
        final import = RegExp(r'''import ["']package:ffi/ffi.dart["'];''');
        expect(import.allMatches(source), hasLength(1));
        var instrumented = source.replaceFirst(
          import,
          'import "package:ffi/ffi.dart" hide calloc;\n'
          'import "test/tracking_allocator.dart";',
        );
        if (name == 'uniffi_runtime.dart') {
          instrumented = instrumented.replaceFirst(
            'class UniffiHandleMap<T> {',
            'class UniffiHandleMap<T> { int get testLength => _map.length;',
          );
        } else {
          instrumented += '\nint callbackHandlesForTest() => FfiConverterCallbackInterfaceConsumer._handleMap.testLength;\nint pureCallbackHandlesForTest() => FfiConverterCallbackInterfacePureConsumer._handleMap.testLength;\n';
        }
        file.writeAsStringSync(instrumented);
      }
      final result = await Process.run(Platform.resolvedExecutable, [
        'test',
        'test/rollback_cases.dart',
        '--reporter',
        'expanded',
      ], workingDirectory: work.path);
      print(result.stdout);
      print(result.stderr);
      expect(result.exitCode, 0);
    } finally {
      work.deleteSync(recursive: true);
    }
  }, timeout: Timeout(Duration(minutes: 3)));
}

Future<void> _copyPackage(Directory from, Directory to) async {
  to.createSync(recursive: true);
  for (final entity in from.listSync()) {
    final name = entity.uri.pathSegments
        .where((segment) => segment.isNotEmpty)
        .last;
    if (name == '.dart_tool') {
      continue;
    }
    if (entity is Directory) {
      await _copyPackage(entity, Directory('${to.path}/$name'));
    } else {
      File(entity.path).copySync('${to.path}/$name');
    }
  }
}

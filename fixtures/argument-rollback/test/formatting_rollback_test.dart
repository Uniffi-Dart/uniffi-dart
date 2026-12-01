import 'package:test/test.dart';
import '../argument_rollback.dart';

class LoggingPacket implements Packet {
  final bool debug;
  LoggingPacket(this.debug);
  @override
  List<Tracked> get objects => [];
  @override
  int get small {
    final error = DetailFormatException('diagnostic');
    expect(UniffiArgumentScope.current, isNotNull);
    expect(debug ? error.debugString() : error.toString(), contains('diagnostic'));
    return 0;
  }
}
void main() {
  for (final debug in [false, true]) {
    test('${debug ? "Debug" : "Display"} has its own argument ownership scope', () {
      final before = liveBytes();
      for (var i = 0; i < 50; i++) {
        expect(() => takePacket(packet: LoggingPacket(debug), small: 256), throwsArgumentError);
      }
      expect(liveBytes(), before);
    });
  }
  test('a failed formatter falls back after releasing its arguments', () {
    final object = Tracked(payload: '', small: 0);
    final error = HolderFormatException(object: object, small: 7);
    expect(error.toString(), 'holder 7');
    // The object is lowered before the out-of-range integer is rejected.
    final failing = HolderFormatException(object: object, small: 256);
    final references = object.references();
    final before = liveBytes();
    for (var i = 0; i < 50; i++) {
      expect(failing.toString(), 'HolderFormatException(Tracked, 256)');
      expect(failing.debugString(), 'HolderFormatException(Tracked, 256)');
    }
    expect(liveBytes(), before);
    expect(object.references(), references);
    object.dispose();
  });
}

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use genco::prelude::*;
use uniffi_bindgen::interface::{AsType, Callable, Type};
use uniffi_bindgen::ComponentInterface;

use super::oracle::AsCodeType;
use super::render::{AsRenderable, Renderable, Renderer, TypeHelperRenderer};
use super::{enums, functions, objects, primitives, records};
use crate::gen::oracle::DartCodeOracle;

type FunctionDefinition = dart::Tokens;

/// Basename (no extension) of the file holding the shared runtime scaffolding.
/// Every generated component file imports it; see [`runtime_scaffolding`].
pub const RUNTIME_MODULE: &str = "uniffi_runtime";

pub struct TypeHelpersRenderer<'a> {
    pub callback_dispatch: bool,
    ci: &'a ComponentInterface,
    include_once_names: RefCell<BTreeMap<String, Type>>,
    // Tracks ad-hoc "include once" names that don't map to a concrete `Type`
    include_once_custom: RefCell<BTreeSet<String>>,
}

impl<'a> TypeHelpersRenderer<'a> {
    pub fn new(ci: &'a ComponentInterface) -> Self {
        Self {
            callback_dispatch: false,
            ci,
            include_once_names: RefCell::new(BTreeMap::new()),
            include_once_custom: RefCell::new(BTreeSet::new()),
        }
    }

    pub fn get_include_names(&self) -> BTreeMap<String, Type> {
        self.include_once_names.clone().into_inner()
    }

    fn register_type_helper(&self, ty: &Type) {
        let canonical_name = ty.as_codetype().canonical_name();
        self.include_once_check(&canonical_name, ty);

        let exception_safe_name = DartCodeOracle::exception_safe_name(&canonical_name);
        if exception_safe_name != canonical_name {
            self.include_once_check(&exception_safe_name, ty);
        }
    }

    fn register_type_helpers(&self, ty: &Type) {
        for ty in ty.iter_types() {
            self.register_type_helper(ty);
        }
    }

    fn register_callable_type_helpers(&self, callable: &dyn Callable) {
        for ty in callable.iter_types() {
            self.register_type_helper(ty);
        }
    }

    fn register_component_interface_type_helpers(&self) {
        for record in self.ci.record_definitions() {
            self.register_type_helpers(&record.as_type());
            for ty in record.iter_types() {
                self.register_type_helpers(ty);
            }
        }

        for enm in self.ci.enum_definitions() {
            self.register_type_helpers(&enm.as_type());
            for ty in enm.iter_types() {
                self.register_type_helpers(ty);
            }
        }

        for obj in self.ci.object_definitions() {
            self.register_type_helpers(&obj.as_type());
            for ty in obj.iter_types() {
                self.register_type_helpers(ty);
            }
        }

        for func in self.ci.function_definitions() {
            self.register_callable_type_helpers(func);
        }

        for callback in self.ci.callback_interface_definitions() {
            self.register_type_helpers(&callback.as_type());
            for ty in callback.iter_types() {
                self.register_type_helpers(ty);
            }
        }
    }
}

impl TypeHelperRenderer for TypeHelpersRenderer<'_> {
    fn callback_dispatch(&self) -> bool {
        self.callback_dispatch
    }
    // Checks if the type imports for each type have already been added
    fn include_once_check(&self, name: &str, ty: &Type) -> bool {
        let mut map = self.include_once_names.borrow_mut();
        let found = map.insert(name.to_string(), ty.clone()).is_some();
        drop(map);
        found
    }

    fn check(&self, name: &str) -> bool {
        let map = self.include_once_names.borrow();
        let contains = map.contains_key(&name.to_string());
        drop(map);
        contains
    }

    fn include_once_by_name(&self, name: &str) -> bool {
        let mut set = self.include_once_custom.borrow_mut();
        !set.insert(name.to_string())
    }

    fn get_object(&self, name: &str) -> Option<&uniffi_bindgen::interface::Object> {
        self.ci.get_object_definition(name)
    }

    fn get_enum(&self, name: &str) -> Option<&uniffi_bindgen::interface::Enum> {
        self.ci.get_enum_definition(name)
    }

    fn get_ci(&self) -> &ComponentInterface {
        self.ci
    }

    fn get_record(&self, name: &str) -> Option<&uniffi_bindgen::interface::Record> {
        self.ci.get_record_definition(name)
    }
}

impl Renderer<(FunctionDefinition, dart::Tokens)> for TypeHelpersRenderer<'_> {
    // TODO: Implimient a two pass system where the first pass will render the main code, and the second pass will render the helper code
    // this is so the generator knows what helper code to include.

    fn render(&self) -> (dart::Tokens, dart::Tokens) {
        // Render all the types and their helpers
        let types_definitions = quote! {
            $( for rec in self.ci.record_definitions() => $(records::generate_record(rec, self)))

            $( for enm in self.ci.enum_definitions() => $(enums::generate_enum(enm, self)))
            $( for obj in self.ci.object_definitions() => $(objects::generate_object(obj, self)))
        };

        // Render all unique imports, sorted alphabetically
        let modules_to_import = self
            .ci
            .iter_external_types()
            .map(|ty| {
                self.ci.namespace_for_type(ty).expect("external type should have module_path")
            })
            .collect::<BTreeSet<_>>();
        let imports: dart::Tokens = quote!(
            $( for imp in modules_to_import {
                $(format!("import \"{}.dart\"", imp));
            })
        );

        // let function_definitions = quote!($( for fun in self.ci.function_definitions() => $(functions::generate_function("this", fun, self))));

        let function_definitions = quote!(
            $(for fun in self.ci.function_definitions() =>
                $(functions::generate_function(fun, self))

            )
        );

        self.register_component_interface_type_helpers();

        // `FfiConverterString` is emitted once, into the shared runtime -- the
        // runtime itself calls it (to lift panic messages), and repeating it here
        // would collide with the re-exported one.
        let helpers_definitions = quote! {
            $(for (_, ty) in self.get_include_names().iter().filter(|(_, ty)| !matches!(ty, Type::String)) =>
                $(ty.as_renderable().render_type_helper(self)) )
        };

        let types_helper_code = quote! {
            import "dart:core";
            import "dart:core" as uniffiCore;
            import "dart:async";
            import "dart:convert";
            import "dart:ffi";
            import "dart:io" show Platform, File, Directory;
            import "dart:isolate";
            import "dart:typed_data";
            import "package:ffi/ffi.dart";
            $(format!("import \"{RUNTIME_MODULE}.dart\";"))
            // Re-exported so a consumer importing only this file still sees the
            // shared runtime types that surface in the generated public API.
            $(format!("export \"{RUNTIME_MODULE}.dart\";"))
            $(imports)

            $(types_definitions)


            $(helpers_definitions)

        };

        (types_helper_code, function_definitions)
    }
}

pub fn generate_type(ty: &Type) -> dart::Tokens {
    match ty {
        Type::UInt8
        | Type::UInt32
        | Type::Int8
        | Type::Int16
        | Type::Int64
        | Type::UInt16
        | Type::Int32 => quote!(int),
        Type::UInt64 => quote!(uniffiCore.BigInt),
        Type::Float32 | Type::Float64 => quote!(double),
        Type::String => quote!(String),
        Type::Bytes => quote!(Uint8List),
        Type::Object { name, .. } => quote!($(DartCodeOracle::class_name(name))),
        Type::Boolean => quote!(bool),
        Type::Optional { inner_type } => quote!($(generate_type(inner_type))?),
        Type::Sequence { inner_type } => quote!(List<$(generate_type(inner_type))>),
        Type::Map { key_type, value_type } => {
            quote!(Map<$(generate_type(key_type)), $(generate_type(value_type))>)
        }
        Type::Enum { name, .. } => quote!($(DartCodeOracle::class_name(name))),
        Type::Duration => quote!(Duration),
        Type::Timestamp => quote!(DateTime),
        Type::Record { name, .. } => quote!($(DartCodeOracle::class_name(name))),
        Type::Custom { name, .. } => quote!($(DartCodeOracle::class_name(name))),
        _ => todo!("Type::{:?}", ty),
    }
}

/// Runtime scaffolding shared by every generated file.
///
/// Emitted once into its own file rather than copied into each component, so
/// that a type crossing a crate boundary -- an error handler declared in a
/// dependency, say -- is the *same* Dart type on both sides. Duplicating these
/// declarations per file makes them nominally distinct and the two halves stop
/// type-checking against each other.
///
/// `ci` only supplies the `rustbuffer_*` symbol names for `RustBuffer`'s own
/// allocator methods. Every component in a generation links into the same
/// cdylib and each exports an equivalent implementation, so any component's
/// names serve for all of them.
pub fn runtime_scaffolding(ci: &ComponentInterface) -> dart::Tokens {
    // `StringCodeType` ignores the renderer it is handed; this one just satisfies
    // the signature.
    let string_converter =
        primitives::StringCodeType.render_type_helper(&TypeHelpersRenderer::new(ci));

    quote! {
        import "dart:async";
        import "dart:convert";
        import "dart:ffi";
        import "dart:io" show Platform, File, Directory;
        import "dart:isolate";
        import "dart:typed_data";
        import "package:ffi/ffi.dart";

        // Convert exactly to a native Dart int, or throw instead of clamping.
        extension UniffiBigIntToInt on BigInt {
            int toIntChecked() {
                if (!isValidInt) {
                    throw RangeError("BigInt does not fit in a Dart int: " + toString());
                }
                return toInt();
            }
        }

        // Lower a collection that already has its stored u64 type without
        // copying it. Its converter still validates every element it writes.
        T uniffiReuseStoredU64<T>(Object? value, T Function() normalize) =>
            value is T ? value : normalize();

        // Preserve entries when int and BigInt inputs normalize to the same key.
        Map<K, V> uniffiNormalizeU64Map<IK, IV, K, V>(
            Map<IK, IV> input, K Function(IK) normalizeKey, V Function(IV) normalizeValue,
        ) {
            final output = <K, V>{};
            for (final entry in input.entries) {
                final key = normalizeKey(entry.key);
                if (output.containsKey(key)) {
                    throw ArgumentError("Duplicate map key after u64 conversion: " + key.toString());
                }
                output[key] = normalizeValue(entry.value);
            }
            return output;
        }

            class UniffiInternalError implements Exception {
                static const int bufferOverflow = 0;
                static const int incompleteData = 1;
                static const int unexpectedOptionalTag = 2;
                static const int unexpectedEnumCase = 3;
                static const int unexpectedNullPointer = 4;
                static const int unexpectedRustCallStatusCode = 5;
                static const int unexpectedRustCallError = 6;
                static const int unexpectedStaleHandle = 7;
                static const int rustPanic = 8;

                final int errorCode;
                final String? panicMessage;

                const UniffiInternalError(this.errorCode, this.panicMessage);

                static UniffiInternalError panicked(String message) {
                return UniffiInternalError(rustPanic, message);
                }

                @override
                String toString() {
                switch (errorCode) {
                    case bufferOverflow:
                    return "UniFfi::BufferOverflow";
                    case incompleteData:
                    return "UniFfi::IncompleteData";
                    case unexpectedOptionalTag:
                    return "UniFfi::UnexpectedOptionalTag";
                    case unexpectedEnumCase:
                    return "UniFfi::UnexpectedEnumCase";
                    case unexpectedNullPointer:
                    return "UniFfi::UnexpectedNullPointer";
                    case unexpectedRustCallStatusCode:
                    return "UniFfi::UnexpectedRustCallStatusCode";
                    case unexpectedRustCallError:
                    return "UniFfi::UnexpectedRustCallError";
                    case unexpectedStaleHandle:
                    return "UniFfi::UnexpectedStaleHandle";
                    case rustPanic:
                    return $[str](UniFfi::rustPanic: $panicMessage);
                    default:
                    return $[str](UniFfi::UnknownError: $errorCode);
                }
                }
            }

            const int CALL_SUCCESS = 0;
            const int CALL_ERROR = 1;
            const int CALL_UNEXPECTED_ERROR = 2;

            final class RustCallStatus extends Struct {
                @Int8()
                external int code;

                external RustBuffer errorBuf;

                //Pointer<RustCallStatus> asPointer() => Pointer<RustCallStatus>.fromAddress(address);
            }

            void checkCallStatus(UniffiRustCallStatusErrorHandler errorHandler, Pointer<RustCallStatus> status) {

                if (status.ref.code == CALL_SUCCESS) {
                return;
                } else if (status.ref.code == CALL_ERROR) {
                    throw uniffiLiftOwnedRustBuffer(status.ref.errorBuf, errorHandler.lift);
                } else if (status.ref.code == CALL_UNEXPECTED_ERROR) {
                    throw uniffiLiftOwnedRustBuffer(status.ref.errorBuf, (buf) {
                        return UniffiInternalError.panicked(
                            buf.len > 0 ? FfiConverterString.lift(buf) : "Rust panic",
                        );
                    });
                } else {
                throw UniffiInternalError.panicked("Unexpected RustCallStatus code: ${status.ref.code}");
                }
            }

            T rustCall<T>(T Function(Pointer<RustCallStatus>) callback, [UniffiRustCallStatusErrorHandler? errorHandler]) {
                final status = calloc<RustCallStatus>();
                try {
                    final result = callback(status);
                    checkCallStatus(errorHandler ?? NullRustCallStatusErrorHandler(), status);
                    return result;
                } finally {
                calloc.free(status);
                }
            }

            // New version that separates FFI call from lifting to avoid deserializing garbage on error
            T rustCallWithLifter<T, F>(F Function(Pointer<RustCallStatus>) ffiCall, T Function(F) lifter, [UniffiRustCallStatusErrorHandler? errorHandler]) {
                final status = calloc<RustCallStatus>();
                try {
                    final rawResult = ffiCall(status);
                    checkCallStatus(errorHandler ?? NullRustCallStatusErrorHandler(), status);
                    return uniffiLiftOwnedRustBuffer(rawResult, lifter);
                } finally {
                    calloc.free(status);
                }
            }

            // Converters borrow their input; FFI boundaries own and release RustBuffers.
            // Scalar and handle results retain their existing converter ownership.
            T uniffiLiftOwnedRustBuffer<T, F>(F value, T Function(F) lift) {
                try {
                    return lift(value);
                } finally {
                    uniffiFreeRustBuffer(value);
                }
            }

            void uniffiFreeRustBuffer<V>(V value) {
                if (value is RustBuffer) {
                    value.free();
                }
            }

            class NullRustCallStatusErrorHandler extends UniffiRustCallStatusErrorHandler {
                @override
                Exception lift(RustBuffer errorBuf) {
                return UniffiInternalError.panicked("Unexpected CALL_ERROR");
                }
            }

            abstract class UniffiRustCallStatusErrorHandler {
                Exception lift(RustBuffer errorBuf);
            }

            // Lowering is synchronous and isolate-local. Nested calls get a separate scope;
            // callbacks entered by Rust run with tracking suspended.
            T uniffiWithoutArgumentTracking<T>(T Function() invoke) {
                final previous = UniffiArgumentScope.current;
                UniffiArgumentScope.current = null;
                try { return invoke(); }
                finally { UniffiArgumentScope.current = previous; }
            }

            T uniffiWithArguments<T>(T Function(UniffiArgumentScope) prepare,
                [Pointer<RustCallStatus>? status]) {
                final previous = UniffiArgumentScope.current;
                final scope = UniffiArgumentScope(status);
                UniffiArgumentScope.current = scope;
                try {
                    return prepare(scope);
                } catch (_) {
                    try {
                        scope.close();
                    } catch (_) {
                        // Preserve the preparation failure after best-effort cleanup.
                    }
                    rethrow;
                } finally {
                    UniffiArgumentScope.current = null;
                    try {
                        scope.close();
                    } finally {
                        UniffiArgumentScope.current = previous;
                    }
                }
            }

            class UniffiArgumentScope {
                static UniffiArgumentScope? current;
                // Reserve cleanup storage before acquiring any arguments. Rollback must
                // still work if a later native allocation keeps failing.
                final Pointer<RustCallStatus> _status;
                final bool _ownsStatus;
                UniffiArgumentScope([Pointer<RustCallStatus>? status])
                    : _status = status ?? calloc<RustCallStatus>(),
                      _ownsStatus = status == null;
                final _owned = <void Function(Pointer<RustCallStatus>)>[];

                void own(void Function(Pointer<RustCallStatus>) release) {
                    _owned.add(release);
                }

                T call<T>(T Function() invoke) {
                    final previous = current;
                    current = null;
                    try {
                        final result = invoke();
                        // A returned error status also means Rust consumed the arguments.
                        _owned.clear();
                        return result;
                    } finally {
                        current = previous;
                    }
                }

                bool _closed = false;

                void close() {
                    if (_closed) return;
                    _closed = true;
                    try {
                        _releaseRemaining();
                    } finally {
                        if (_ownsStatus) calloc.free(_status);
                    }
                }

                void _releaseRemaining() {
                    Object? firstError;
                    StackTrace? firstStack;
                    while (_owned.isNotEmpty) {
                        final release = _owned.removeLast();
                        try {
                            _status.ref.code = CALL_SUCCESS;
                            release(_status);
                            checkCallStatus(NullRustCallStatusErrorHandler(), _status);
                        } catch (error, stack) {
                            firstError ??= error;
                            firstStack ??= stack;
                        }
                    }
                    if (firstError != null) {
                        Error.throwWithStackTrace(firstError, firstStack!);
                    }
                }
            }

            final class RustBuffer extends Struct {
                @Uint64()
                external int capacity;

                @Uint64()
                external int len;

                external Pointer<Uint8> data;

                static RustBuffer alloc(int size) {
                    final buffer = rustCall((status) => $(ci.ffi_rustbuffer_alloc().name())(size, status));
                    UniffiArgumentScope.current?.own((status) => $(ci.ffi_rustbuffer_free().name())(buffer, status));
                    return buffer;
                }

                static RustBuffer fromBytes(ForeignBytes bytes) {
                    final buffer = rustCall((status) => $(ci.ffi_rustbuffer_from_bytes().name())(bytes, status));
                    UniffiArgumentScope.current?.own((status) => $(ci.ffi_rustbuffer_free().name())(buffer, status));
                    return buffer;
                }

                // static RustBuffer from(Pointer<Uint8> bytes, int len) {
                //   final foreignBytes = ForeignBytes(len: len, data: bytes);
                //   return rustCall((status) => _UniffiLib.instance.ffi_uniffi_futures_rustbuffer_from_bytes(foreignBytes));
                // }

                void free() {
                    rustCall((status) => $(ci.ffi_rustbuffer_free().name())(this, status));
                }

                RustBuffer reserve(int additionalCapacity) {
                return rustCall((status) => $(ci.ffi_rustbuffer_reserve().name())(this, additionalCapacity, status));
                }

                Uint8List asUint8List() {
                final dataList = data.asTypedList(len);
                final byteData = ByteData.sublistView(dataList);
                return Uint8List.view(byteData.buffer);
                }

                @override
                String toString() {
                return "RustBuffer{capacity: $capacity, len: $len, data: $data}";
                }
            }

            RustBuffer toRustBuffer(Uint8List data) {
                final length = data.length;

                final frameData = calloc<Uint8>(length);
                try {
                    frameData.asTypedList(length).setAll(0, data);
                    final bytes = calloc<ForeignBytes>();
                    try {
                        bytes.ref.len = length;
                        bytes.ref.data = frameData;
                        return RustBuffer.fromBytes(bytes.ref);
                    } finally {
                        calloc.free(bytes);
                    }
                } finally {
                    calloc.free(frameData);
                }
            }

            final class ForeignBytes extends Struct {
                @Int32()
                external int len;
                external Pointer<Uint8> data;

                //ForeignBytes({required this.len, required this.data});

                // factory ForeignBytes.fromTypedData(Uint8List typedData) {
                //   final data = calloc<Uint8>(typedData.length);
                //   final dataList = data.asTypedList(typedData.length);
                //   dataList.setAll(0, typedData);
                //   return ForeignBytes(len: typedData.length, data: data);
                // }

                void free() {
                calloc.free(data);
                }
            }

            class LiftRetVal<T> {
                final T value;
                final int bytesRead;
                const LiftRetVal(this.value, this.bytesRead);

                LiftRetVal<T> copyWithOffset(int offset) {
                    return LiftRetVal(value, bytesRead + offset);
                }
            }

            abstract class FfiConverter<D, F> {
                const FfiConverter();

                D lift(F value);
                F lower(D value);
                D read(ByteData buffer, int offset);
                void write(D value, ByteData buffer, int offset);
                int size(D value);
            }

            mixin FfiConverterPrimitive<T> on FfiConverter<T, T> {
                @override
                T lift(T value) => value;

                @override
                T lower(T value) => value;
            }

            Uint8List createUint8ListFromInt(int value) {
                int length = value.bitLength ~/ 8 + 1;

                // Ensure the length is either 4 or 8
                if (length != 4 && length != 8) {
                length = (value < 0x100000000) ? 4 : 8;
                }

                Uint8List uint8List = Uint8List(length);

                for (int i = length - 1; i >= 0; i--) {
                uint8List[i] = value & 0xFF;
                value >>= 8;
                }

                return uint8List;
            }


            const int UNIFFI_RUST_FUTURE_POLL_READY = 0;
            const int UNIFFI_RUST_FUTURE_POLL_MAYBE_READY = 1;

            typedef UniffiRustFutureContinuationCallback = Void Function(Uint64, Int8);

            final _uniffiRustFutureContinuationHandles = UniffiHandleMap<Completer<int>>();

            Future<T> uniffiRustCallAsync<T, F>(
                int Function() rustFutureFunc,
                void Function(int, Pointer<NativeFunction<UniffiRustFutureContinuationCallback>>, int) pollFunc,
                F Function(int, Pointer<RustCallStatus>) completeFunc,
                void Function(int) freeFunc,
                T Function(F) liftFunc, [
                UniffiRustCallStatusErrorHandler? errorHandler,
            ]) async {
                final rustFuture = rustFutureFunc();
                final completer = Completer<int>();
                final handle = _uniffiRustFutureContinuationHandles.insert(completer);
                final callbackData = handle;

                late final NativeCallable<UniffiRustFutureContinuationCallback> callback;

                void repoll() {
                    pollFunc(
                        rustFuture,
                        callback.nativeFunction,
                        callbackData,
                    );
                }

                void onResponse(int data, int pollResult) {
                    if (pollResult == UNIFFI_RUST_FUTURE_POLL_READY) {
                        final readyCompleter =
                            _uniffiRustFutureContinuationHandles.maybeRemove(data);
                        if (readyCompleter != null && !readyCompleter.isCompleted) {
                            readyCompleter.complete(pollResult);
                        }
                    } else if (pollResult == UNIFFI_RUST_FUTURE_POLL_MAYBE_READY) {
                        repoll();
                    } else {
                        final errorCompleter =
                            _uniffiRustFutureContinuationHandles.maybeRemove(data);
                        if (errorCompleter != null && !errorCompleter.isCompleted) {
                            errorCompleter.completeError(
                                UniffiInternalError.panicked(
                                    "Unexpected poll result from Rust future: $pollResult",
                                ),
                            );
                        }
                    }
                }

                callback = NativeCallable<UniffiRustFutureContinuationCallback>.listener(
                  onResponse,
                );

                try {
                    repoll();
                    await completer.future;

                    final status = calloc<RustCallStatus>();
                    try {
                        final result = completeFunc(rustFuture, status);
                        checkCallStatus(
                            errorHandler ?? NullRustCallStatusErrorHandler(),
                            status,
                        );
                        return uniffiLiftOwnedRustBuffer(result, liftFunc);
                    } finally {
                        calloc.free(status);
                    }
                } finally {
                    callback.close();
                    _uniffiRustFutureContinuationHandles.maybeRemove(handle);
                    freeFunc(rustFuture);
                }
            }

            typedef UniffiForeignFutureFree = Void Function(Uint64);
            typedef UniffiForeignFutureFreeDart = void Function(int);

            class UniffiForeignFutureState {
                bool cancelled = false;
            }

            final uniffiForeignFutureHandleMap = UniffiHandleMap<UniffiForeignFutureState>();

            void _uniffiForeignFutureFree(int handle) {
                final state = uniffiForeignFutureHandleMap.maybeRemove(handle);
                if (state != null) {
                    state.cancelled = true;
                }
            }

            final Pointer<NativeFunction<UniffiForeignFutureFree>>
                uniffiForeignFutureFreePointer =
                    Pointer.fromFunction<UniffiForeignFutureFree>(_uniffiForeignFutureFree);

            final class UniffiForeignFuture extends Struct {
                @Uint64()
                external int handle;

                external Pointer<NativeFunction<UniffiForeignFutureFree>> free;
            }

            // As of uniffi 0.30, foreign handles must always have the lowest bit set
            // This is achieved here with an odd number sequence.
            class UniffiHandleMap<T> {
                final Map<int, T> _map = {};
                int _counter = 1;

                int insert(T obj) {
                final handle = _counter;
                _counter += 2;
                _map[handle] = obj;
                return handle;
                }

                T get(int handle) {
                final obj = _map[handle];
                if (obj == null) {
                    throw UniffiInternalError(
                        UniffiInternalError.unexpectedStaleHandle, "Handle not found");
                }
                return obj;
                }

                T remove(int handle) {
                final obj = maybeRemove(handle);
                if (obj == null) {
                    throw UniffiInternalError(
                        UniffiInternalError.unexpectedStaleHandle, "Handle not found");
                }
                return obj;
                }

                T? maybeRemove(int handle) {
                return _map.remove(handle);
                }
            }


        $(string_converter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_names_iterate_in_name_order() {
        let ci = ComponentInterface::new("determinism");
        let renderer = TypeHelpersRenderer::new(&ci);

        renderer.include_once_check("z", &Type::String);
        renderer.include_once_check("a", &Type::UInt8);
        renderer.include_once_check("m", &Type::Boolean);

        let names: Vec<_> = renderer.get_include_names().keys().cloned().collect();
        assert_eq!(names, ["a", "m", "z"]);
    }
}

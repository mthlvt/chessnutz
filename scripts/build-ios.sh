#!/usr/bin/env bash
set -euo pipefail

# Build Chessnutz Rust core for iOS and generate Swift bindings
# Usage: ./scripts/build-ios.sh

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BUILD_DIR="$ROOT_DIR/build/ios"
SWIFT_OUT="$BUILD_DIR/swift"
FRAMEWORK_NAME="ChessnutzCore"

echo "=== Building Chessnutz for iOS ==="
echo "Root: $ROOT_DIR"

# Step 1: Build for iOS device (arm64)
echo ""
echo "--- Step 1: Building for iOS device (aarch64-apple-ios) ---"
cargo build --target aarch64-apple-ios --release -p chessnutz-uniffi-bridge

# Step 2: Build for iOS simulator (arm64)
echo ""
echo "--- Step 2: Building for iOS Simulator (aarch64-apple-ios-sim) ---"
cargo build --target aarch64-apple-ios-sim --release -p chessnutz-uniffi-bridge

# Step 3: Generate Swift bindings
echo ""
echo "--- Step 3: Generating Swift bindings ---"
mkdir -p "$SWIFT_OUT/Sources" "$SWIFT_OUT/Headers"

cargo run -p chessnutz-uniffi-bridge --bin uniffi-bindgen -- \
    generate \
    --library "$ROOT_DIR/target/aarch64-apple-ios/release/libchessnutz_uniffi_bridge.a" \
    --language swift \
    --out-dir "$SWIFT_OUT/Sources"

# Move the header and modulemap (rename to module.modulemap for Xcode auto-discovery)
mv "$SWIFT_OUT/Sources/"*.h "$SWIFT_OUT/Headers/" 2>/dev/null || true
mv "$SWIFT_OUT/Sources/"*.modulemap "$SWIFT_OUT/Headers/module.modulemap" 2>/dev/null || true

# Step 4: Create XCFramework
echo ""
echo "--- Step 4: Creating XCFramework ---"
rm -rf "$BUILD_DIR/$FRAMEWORK_NAME.xcframework"

xcodebuild -create-xcframework \
    -library "$ROOT_DIR/target/aarch64-apple-ios/release/libchessnutz_uniffi_bridge.a" \
    -headers "$SWIFT_OUT/Headers" \
    -library "$ROOT_DIR/target/aarch64-apple-ios-sim/release/libchessnutz_uniffi_bridge.a" \
    -headers "$SWIFT_OUT/Headers" \
    -output "$BUILD_DIR/$FRAMEWORK_NAME.xcframework"

echo ""
echo "=== Build complete ==="
echo "XCFramework: $BUILD_DIR/$FRAMEWORK_NAME.xcframework"
echo "Swift sources: $SWIFT_OUT/Sources/"
echo ""
echo "To use in Xcode:"
echo "  1. Drag $FRAMEWORK_NAME.xcframework into your project"
echo "  2. Add the .swift file from $SWIFT_OUT/Sources/ to your project"

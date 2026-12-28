#!/bin/sh
# Checks the Android code: format and lint (detekt against detekt-baseline.xml), then the unit tests.
# The release sources are compiled too, as main code can't use src/debug there. That needs no signing key.
set -e
cd "$(dirname "$0")"
[ -n "$JAVA_HOME" ] || export JAVA_HOME=/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home
[ -n "$ANDROID_HOME" ] || export ANDROID_HOME=/opt/homebrew/share/android-commandlinetools
./gradlew -q :app:detekt testDebugUnitTest :app:compileReleaseKotlin -x :app:preReleaseBuild

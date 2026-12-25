/** club-device's build files, manifest, fuzz harness and readme (invented). */

export const miscSources: Record<string, string> = {
  'README.md': `# club-device

Links an Android device to a WhatsApp account and drives it over adb.

## Build

\`\`\`sh
./gradlew :app:assembleDebug
adb install app/build/outputs/apk/debug/app-debug.apk
\`\`\`

## Layout

- \`app/\` the Android app: login, token store, the adb bridge
- \`fuzz/\` a libFuzzer harness for the pairing-code parser
- \`docs/\` specs and plans
`,

  'settings.gradle.kts': `rootProject.name = "club-device"

include(":app")
`,

  'app/build.gradle.kts': `plugins {
    id("com.android.application")
    kotlin("android")
}

android {
    namespace = "club.device"
    compileSdk = 36

    defaultConfig {
        applicationId = "club.device"
        minSdk = 29
        targetSdk = 36
    }
}

dependencies {
    implementation("androidx.activity:activity-compose:1.12.0")
    implementation("androidx.security:security-crypto:1.1.0")
    testImplementation(kotlin("test"))
}
`,

  'app/src/main/AndroidManifest.xml': `<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <uses-permission android:name="android.permission.INTERNET" />

    <application
        android:label="club device"
        android:allowBackup="false">
        <activity
            android:name=".MainActivity"
            android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
`,

  'app/src/test/LoginManagerTest.kt': `package club.device.login

import kotlin.test.Test
import kotlin.test.assertEquals

class LoginManagerTest {

    @Test
    fun formatPhoneKeepsDigitsOnly() {
        assertEquals("5581999990000", formatPhone("+55 (81) 99999-0000"))
    }
}
`,

  'fuzz/harness.c': `#include <stddef.h>
#include <stdint.h>
#include <string.h>

/* Parses an 8-character pairing code; returns 0 when it is well formed. */
int parse_code(const char *code, size_t len);

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    char buf[16];

    if (size >= sizeof buf) {
        return 0;
    }

    memcpy(buf, data, size);
    buf[size] = '\\0';
    parse_code(buf, size);

    return 0;
}
`,

  'fuzz/corpora.txt': `ABCD-1234
0000-0000
ZZZZ-9999
`,
};

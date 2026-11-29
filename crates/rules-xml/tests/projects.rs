//! The rules about project and configuration files: Maven, Android, Spring, `web.xml`
//! and .NET.

mod common;

use common::{count, example};

const POM: &str = "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n";

#[test]
fn maven_insecure_repository() {
    example(
        "maven-insecure-repository",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <repositories>
    <repository><id>old</id><url>http://repo.example.org/maven2</url></repository> <!-- want \"over unencrypted HTTP\" -->
    <repository><id>new</id><url>https://repo.example.org/maven2</url></repository>
  </repositories>
</project>
"
        ),
    );
}

#[test]
fn maven_duplicate_dependency() {
    example(
        "maven-duplicate-dependency",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <dependencies>
    <dependency><groupId>junit</groupId><artifactId>junit</artifactId><version>4.13.2</version></dependency>
    <dependency><groupId>junit</groupId><artifactId>junit</artifactId><version>4.12</version></dependency> <!-- want \"is declared above already\" -->
  </dependencies>
</project>
"
        ),
    );
}

#[test]
fn maven_duplicate_plugin() {
    example(
        "maven-duplicate-plugin",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <build><plugins>
    <plugin><artifactId>maven-jar-plugin</artifactId><version>3.3.0</version></plugin>
    <plugin><artifactId>maven-jar-plugin</artifactId><version>3.4.0</version></plugin> <!-- want \"is declared above already\" -->
  </plugins></build>
</project>
"
        ),
    );
}

#[test]
fn maven_dynamic_version() {
    example(
        "maven-dynamic-version",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <dependencies>
    <dependency><groupId>a</groupId><artifactId>b</artifactId><version>[1.0,)</version></dependency> <!-- want \"changes from build to build\" -->
    <dependency><groupId>a</groupId><artifactId>c</artifactId><version>LATEST</version></dependency> <!-- want \"changes from build to build\" -->
    <dependency><groupId>a</groupId><artifactId>d</artifactId><version>1.2.3</version></dependency>
  </dependencies>
</project>
"
        ),
    );
}

#[test]
fn maven_system_scope() {
    example(
        "maven-system-scope",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <dependencies>
    <dependency><groupId>a</groupId><artifactId>b</artifactId><version>1</version><scope>system</scope></dependency> <!-- want \"is deprecated\" -->
  </dependencies>
</project>
"
        ),
    );
}

#[test]
fn maven_legacy_property() {
    example(
        "maven-legacy-property",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <properties><app.version>${{pom.version}}</app.version></properties> <!-- want \"write `${{project.version}}`\" -->
  <name>${{project.artifactId}}</name>
</project>
"
        ),
    );
}

#[test]
fn maven_snapshot_in_release() {
    example(
        "maven-snapshot-in-release",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <version>2.0.0</version>
  <dependencies>
    <dependency><groupId>a</groupId><artifactId>b</artifactId><version>1.1-SNAPSHOT</version></dependency> <!-- want \"depends on a snapshot\" -->
  </dependencies>
</project>
"
        ),
    );
}

#[test]
fn maven_missing_model_version() {
    assert_eq!(
        count("maven-missing-model-version", &format!("{POM}<artifactId>a</artifactId>\n</project>\n")),
        1
    );
    assert_eq!(
        count(
            "maven-missing-model-version",
            &format!("{POM}<modelVersion>4.0.0</modelVersion>\n</project>\n")
        ),
        0
    );
}

#[test]
fn maven_plugin_without_version() {
    example(
        "maven-plugin-without-version",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <build><plugins>
    <plugin><artifactId>maven-surefire-plugin</artifactId></plugin> <!-- want \"has no version\" -->
    <plugin><artifactId>maven-jar-plugin</artifactId><version>3.4.0</version></plugin>
  </plugins></build>
</project>
"
        ),
    );
}

#[test]
fn maven_missing_encoding() {
    assert_eq!(
        count("maven-missing-encoding", &format!("{POM}<modelVersion>4.0.0</modelVersion>\n</project>\n")),
        1
    );
    let with = format!(
        "{POM}<modelVersion>4.0.0</modelVersion>\n<properties><project.build.sourceEncoding>UTF-8</project.build.sourceEncoding></properties>\n</project>\n"
    );
    assert_eq!(count("maven-missing-encoding", &with), 0);
}

#[test]
fn maven_dependency_without_version() {
    example(
        "maven-dependency-without-version",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <dependencies>
    <dependency><groupId>a</groupId><artifactId>b</artifactId></dependency> <!-- want \"has no version\" -->
  </dependencies>
</project>
"
        ),
    );
}

#[test]
fn maven_skipped_tests() {
    example(
        "maven-skipped-tests",
        &format!(
            "{POM}  <modelVersion>4.0.0</modelVersion>
  <properties>
    <maven.test.skip>true</maven.test.skip> <!-- want \"never run\" -->
  </properties>
</project>
"
        ),
    );
}

const MANIFEST: &str = "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\">\n";

#[test]
fn android_debuggable() {
    example(
        "android-debuggable",
        &format!(
            "{MANIFEST}  <application android:debuggable=\"true\"/> <!-- want \"can be debugged\" -->\n</manifest>\n"
        ),
    );
}

#[test]
fn android_cleartext_traffic() {
    example(
        "android-cleartext-traffic",
        &format!(
            "{MANIFEST}  <application android:usesCleartextTraffic=\"true\"/> <!-- want \"unencrypted HTTP\" -->\n</manifest>\n"
        ),
    );
}

#[test]
fn android_backup_allowed() {
    example(
        "android-backup-allowed",
        &format!(
            "{MANIFEST}  <application android:allowBackup=\"true\"/> <!-- want \"backups copy\" -->\n</manifest>\n"
        ),
    );
    assert_eq!(
        count(
            "android-backup-allowed",
            &format!(
                "{MANIFEST}<application android:allowBackup=\"true\" android:fullBackupContent=\"@xml/rules\"/>\n</manifest>\n"
            )
        ),
        0
    );
}

#[test]
fn android_backup_unset() {
    assert_eq!(count("android-backup-unset", &format!("{MANIFEST}<application/>\n</manifest>\n")), 1);
    assert_eq!(
        count(
            "android-backup-unset",
            &format!("{MANIFEST}<application android:allowBackup=\"false\"/>\n</manifest>\n")
        ),
        0
    );
}

#[test]
fn android_exported_without_permission() {
    example(
        "android-exported-without-permission",
        &format!(
            "{MANIFEST}  <application android:allowBackup=\"false\">
    <service android:name=\".SyncService\" android:exported=\"true\"/> <!-- want \"can be used by any app\" -->
    <service android:name=\".Safe\" android:exported=\"true\" android:permission=\"com.x.BIND\"/>
    <activity android:name=\".Main\" android:exported=\"true\">
      <intent-filter><action android:name=\"android.intent.action.MAIN\"/><category android:name=\"android.intent.category.LAUNCHER\"/></intent-filter>
    </activity>
  </application>
</manifest>
"
        ),
    );
}

#[test]
fn android_implicit_export() {
    example(
        "android-implicit-export",
        &format!(
            "{MANIFEST}  <application>
    <receiver android:name=\".Boot\"> <!-- want \"has an intent filter but no `android:exported`\" -->
      <intent-filter><action android:name=\"android.intent.action.BOOT_COMPLETED\"/></intent-filter>
    </receiver>
    <receiver android:name=\".Inner\"/>
  </application>
</manifest>
"
        ),
    );
}

#[test]
fn android_normal_permission() {
    example(
        "android-normal-permission",
        &format!(
            "{MANIFEST}  <permission android:name=\"com.x.READ\"/> <!-- want \"any app is granted\" -->
  <permission android:name=\"com.x.WRITE\" android:protectionLevel=\"signature\"/>
</manifest>
"
        ),
    );
}

#[test]
fn android_test_only() {
    example(
        "android-test-only",
        &format!(
            "{MANIFEST}  <application android:testOnly=\"true\"/> <!-- want \"cannot be published\" -->\n</manifest>\n"
        ),
    );
}

#[test]
fn android_secret_in_manifest() {
    example(
        "android-secret-in-manifest",
        &format!(
            "{MANIFEST}  <application>
    <meta-data android:name=\"com.example.API_KEY\" android:value=\"AIzaSyD-1234567890abcdef\"/> <!-- want \"ships in the app\" -->
    <meta-data android:name=\"com.google.android.geo.API_KEY\" android:value=\"${{mapsKey}}\"/>
    <meta-data android:name=\"com.example.TOKEN\" android:value=\"@string/token\"/>
  </application>
</manifest>
"
        ),
    );
}

#[test]
fn android_task_hijacking() {
    example(
        "android-task-hijacking",
        &format!(
            "{MANIFEST}  <application>
    <activity android:name=\".A\" android:launchMode=\"singleTask\"/> <!-- want \"can be joined by another app\" -->
    <activity android:name=\".B\" android:launchMode=\"singleTask\" android:taskAffinity=\"\"/>
  </application>
</manifest>
"
        ),
    );
}

#[test]
fn android_shared_user_id() {
    example(
        "android-shared-user-id",
        "<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" android:sharedUserId=\"com.x.shared\"> <!-- want \"is deprecated\" -->\n</manifest>\n",
    );
}

#[test]
fn android_cleartext_config() {
    example(
        "android-cleartext-config",
        r#"<network-security-config>
  <base-config cleartextTrafficPermitted="true"> <!-- want "permits unencrypted HTTP" -->
    <trust-anchors>
      <certificates src="user"/> <!-- want "can be intercepted" -->
    </trust-anchors>
  </base-config>
  <debug-overrides><trust-anchors><certificates src="user"/></trust-anchors></debug-overrides>
</network-security-config>
"#,
    );
}

#[test]
fn spring_csrf_disabled() {
    example(
        "spring-csrf-disabled",
        r#"<beans:beans xmlns="http://www.springframework.org/schema/security" xmlns:beans="http://www.springframework.org/schema/beans">
  <http>
    <csrf disabled="true"/> <!-- want "is turned off" -->
  </http>
</beans:beans>
"#,
    );
}

#[test]
fn spring_duplicate_bean() {
    example(
        "spring-duplicate-bean",
        r#"<beans>
  <bean id="dataSource" class="a.B"/>
  <bean id="dataSource" class="a.C"/> <!-- want "is defined above already" -->
</beans>
"#,
    );
}

#[test]
fn web_constraint_without_auth() {
    example(
        "web-constraint-without-auth",
        r#"<web-app>
  <security-constraint> <!-- want "everyone may use these resources" -->
    <web-resource-collection><url-pattern>/admin/*</url-pattern></web-resource-collection>
  </security-constraint>
</web-app>
"#,
    );
}

#[test]
fn web_method_constraint() {
    example(
        "web-method-constraint",
        r#"<web-app>
  <security-constraint>
    <web-resource-collection> <!-- want "bypass the constraint" -->
      <url-pattern>/admin/*</url-pattern>
      <http-method>GET</http-method>
    </web-resource-collection>
    <auth-constraint><role-name>admin</role-name></auth-constraint>
  </security-constraint>
</web-app>
"#,
    );
}

#[test]
fn web_insecure_session_cookie() {
    example(
        "web-insecure-session-cookie",
        r#"<web-app>
  <session-config>
    <cookie-config><http-only>true</http-only></cookie-config> <!-- want "not marked `secure`" -->
  </session-config>
</web-app>
"#,
    );
}

#[test]
fn web_undefined_servlet() {
    example(
        "web-undefined-servlet",
        r#"<web-app>
  <servlet><servlet-name>api</servlet-name><servlet-class>a.Api</servlet-class></servlet>
  <servlet-mapping><servlet-name>api</servlet-name><url-pattern>/api/*</url-pattern></servlet-mapping>
  <servlet-mapping><servlet-name>apl</servlet-name><url-pattern>/x/*</url-pattern></servlet-mapping> <!-- want "no servlet named `apl`" -->
</web-app>
"#,
    );
}

#[test]
fn web_directory_listing() {
    example(
        "web-directory-listing",
        r#"<web-app>
  <servlet>
    <servlet-name>default</servlet-name>
    <init-param><param-name>listings</param-name><param-value>true</param-value></init-param> <!-- want "show every file" -->
  </servlet>
</web-app>
"#,
    );
}

#[test]
fn web_long_session() {
    example(
        "web-long-session",
        r#"<web-app>
  <session-config><session-timeout>-1</session-timeout></session-config> <!-- want "sessions last forever" -->
</web-app>
"#,
    );
}

#[test]
fn web_missing_error_page() {
    assert_eq!(
        count(
            "web-missing-error-page",
            "<web-app><servlet><servlet-name>a</servlet-name></servlet></web-app>\n"
        ),
        1
    );
    let covered = "<web-app><servlet><servlet-name>a</servlet-name></servlet><error-page><error-code>500</error-code><location>/e</location></error-page></web-app>\n";
    assert_eq!(count("web-missing-error-page", covered), 0);
}

#[test]
fn web_transport_not_confidential() {
    example(
        "web-transport-not-confidential",
        r#"<web-app>
  <security-constraint> <!-- want "do not require HTTPS" -->
    <web-resource-collection><url-pattern>/admin/*</url-pattern></web-resource-collection>
    <auth-constraint><role-name>admin</role-name></auth-constraint>
  </security-constraint>
</web-app>
"#,
    );
}

const PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n";

#[test]
fn dotnet_duplicate_package() {
    example(
        "dotnet-duplicate-package",
        &format!(
            "{PROJECT}  <ItemGroup>
    <PackageReference Include=\"Serilog\" Version=\"3.1.1\"/>
    <PackageReference Include=\"serilog\" Version=\"2.12.0\"/> <!-- want \"is referenced above already\" -->
  </ItemGroup>
</Project>
"
        ),
    );
}

#[test]
fn dotnet_floating_version() {
    example(
        "dotnet-floating-version",
        &format!(
            "{PROJECT}  <ItemGroup>
    <PackageReference Include=\"Serilog\" Version=\"3.*\"/> <!-- want \"the version floats\" -->
  </ItemGroup>
</Project>
"
        ),
    );
}

#[test]
fn dotnet_end_of_life_framework() {
    example(
        "dotnet-end-of-life-framework",
        &format!(
            "{PROJECT}  <PropertyGroup>
    <TargetFramework>netcoreapp3.1</TargetFramework> <!-- want \"out of support\" -->
  </PropertyGroup>
</Project>
"
        ),
    );
}

#[test]
fn dotnet_absolute_hint_path() {
    example(
        "dotnet-absolute-hint-path",
        &format!(
            "{PROJECT}  <ItemGroup>
    <Reference Include=\"Foo\"><HintPath>C:\\libs\\Foo.dll</HintPath></Reference> <!-- want \"exists only on the machine\" -->
    <Reference Include=\"Bar\"><HintPath>..\\libs\\Bar.dll</HintPath></Reference>
  </ItemGroup>
</Project>
"
        ),
    );
}

#[test]
fn dotnet_unsafe_blocks() {
    example(
        "dotnet-unsafe-blocks",
        &format!(
            "{PROJECT}  <PropertyGroup><AllowUnsafeBlocks>true</AllowUnsafeBlocks></PropertyGroup> <!-- want \"allows `unsafe` code\" -->\n</Project>\n"
        ),
    );
}

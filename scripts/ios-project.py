#!/usr/bin/env python3
"""Writes app/ChaozMobile/App/ChaozMobile.xcodeproj, the project of the iOS app (F112, ADR-048).

The code is in the Swift package app/ChaozMobile (ChaozMobileUI); the project only has the app
target, its settings, and its entitlements. Change this script, not the project, and run it again:
    python3 scripts/ios-project.py
The ids come from the names, so the project is the same each time.
"""
import hashlib
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "app/ChaozMobile/App/ChaozMobile.xcodeproj"
TEAM = "6X9SR4MVJ7"
BUNDLE = "at.73c.chaoz"
VERSION = "0.1.0"
DEPLOY = "27.0"


def oid(name):
    return hashlib.md5(name.encode()).hexdigest()[:24].upper()


objects = []


def add(key, body):
    objects.append(f"\t\t{oid(key)} /* {key} */ = {{{body}}};")


add("ref:ChaozApp.swift", 'isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = ChaozApp.swift; sourceTree = "<group>"; ')
add("ref:Info.plist", 'isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; ')
add("ref:Chaoz.entitlements", 'isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = Chaoz.entitlements; sourceTree = "<group>"; ')
# The fonts of the Mac app, as a folder in the bundle (Fonts.register of ChaozMobileUI).
add("ref:Fonts", 'isa = PBXFileReference; lastKnownFileType = folder; name = Fonts; path = ../../Chaoz/Resources/Fonts; sourceTree = "<group>"; ')
add("ref:app", "isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = Chaoz.app; sourceTree = BUILT_PRODUCTS_DIR; ")
add("bf:ChaozApp.swift", f"isa = PBXBuildFile; fileRef = {oid('ref:ChaozApp.swift')}; ")
add("bf:Fonts", f"isa = PBXBuildFile; fileRef = {oid('ref:Fonts')}; ")
add("bf:pkg:ChaozMobileUI", f"isa = PBXBuildFile; productRef = {oid('pd:ChaozMobileUI')}; ")
add("group:main", f'isa = PBXGroup; children = ({oid("ref:ChaozApp.swift")}, {oid("ref:Chaoz.entitlements")}, {oid("ref:Info.plist")}, {oid("ref:Fonts")}, {oid("group:products")}, ); sourceTree = "<group>"; ')
add("group:products", f'isa = PBXGroup; children = ({oid("ref:app")}, ); name = Products; sourceTree = "<group>"; ')
add("ph:src", f"isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = ({oid('bf:ChaozApp.swift')}, ); runOnlyForDeploymentPostprocessing = 0; ")
add("ph:fw", f"isa = PBXFrameworksBuildPhase; buildActionMask = 2147483647; files = ({oid('bf:pkg:ChaozMobileUI')}, ); runOnlyForDeploymentPostprocessing = 0; ")
add("ph:res", f"isa = PBXResourcesBuildPhase; buildActionMask = 2147483647; files = ({oid('bf:Fonts')}, ); runOnlyForDeploymentPostprocessing = 0; ")
add("pkg:mobile", "isa = XCLocalSwiftPackageReference; relativePath = ..; ")
add("pd:ChaozMobileUI", f"isa = XCSwiftPackageProductDependency; package = {oid('pkg:mobile')}; productName = ChaozMobileUI; ")
add("target:app",
    f"isa = PBXNativeTarget; buildConfigurationList = {oid('cl:app')}; buildPhases = ({oid('ph:src')}, {oid('ph:fw')}, {oid('ph:res')}, ); "
    f"buildRules = (); dependencies = (); name = Chaoz; packageProductDependencies = ({oid('pd:ChaozMobileUI')}, ); "
    f'productName = Chaoz; productReference = {oid("ref:app")}; productType = "com.apple.product-type.application"; ')
add("project",
    f"isa = PBXProject; attributes = {{BuildIndependentTargetsInParallel = 1; LastSwiftUpdateCheck = 2730; LastUpgradeCheck = 2730; }}; "
    f'buildConfigurationList = {oid("cl:project")}; compatibilityVersion = "Xcode 15.0"; developmentRegion = en; hasScannedForEncodings = 0; '
    f"knownRegions = (en, Base, ); mainGroup = {oid('group:main')}; packageReferences = ({oid('pkg:mobile')}, ); "
    f'productRefGroup = {oid("group:products")}; projectDirPath = ""; projectRoot = ""; targets = ({oid("target:app")}, ); ')

common = (f"ALWAYS_SEARCH_USER_PATHS = NO; CODE_SIGN_STYLE = Automatic; DEVELOPMENT_TEAM = {TEAM}; IPHONEOS_DEPLOYMENT_TARGET = {DEPLOY}; "
          'SDKROOT = iphoneos; SWIFT_VERSION = 5.0; TARGETED_DEVICE_FAMILY = "1,2"; '
          # The core has an arm64 slice only for the Simulator (scripts/build-swift-core.sh).
          '"EXCLUDED_ARCHS[sdk=iphonesimulator*]" = x86_64; ')
app = ("ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon; CODE_SIGN_ENTITLEMENTS = Chaoz.entitlements; CURRENT_PROJECT_VERSION = 1; "
       'GENERATE_INFOPLIST_FILE = YES; INFOPLIST_FILE = Info.plist; INFOPLIST_KEY_CFBundleDisplayName = chaoz; INFOPLIST_KEY_LSApplicationCategoryType = "public.app-category.productivity"; '
       "INFOPLIST_KEY_UIApplicationSceneManifest_Generation = YES; INFOPLIST_KEY_UIApplicationSupportsIndirectInputEvents = YES; "
       "INFOPLIST_KEY_UILaunchScreen_Generation = YES; "
       '"INFOPLIST_KEY_UISupportedInterfaceOrientations_iPad" = "UIInterfaceOrientationPortrait UIInterfaceOrientationPortraitUpsideDown UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight"; '
       '"INFOPLIST_KEY_UISupportedInterfaceOrientations_iPhone" = "UIInterfaceOrientationPortrait UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight"; '
       f'LD_RUNPATH_SEARCH_PATHS = ("$(inherited)", "@executable_path/Frameworks", ); MARKETING_VERSION = {VERSION}; '
       f'PRODUCT_BUNDLE_IDENTIFIER = {BUNDLE}; PRODUCT_NAME = Chaoz; ')
for c in ["Debug", "Release"]:
    extra = ('ONLY_ACTIVE_ARCH = YES; ENABLE_TESTABILITY = YES; SWIFT_OPTIMIZATION_LEVEL = "-Onone"; DEBUG_INFORMATION_FORMAT = dwarf; '
             if c == "Debug" else 'SWIFT_OPTIMIZATION_LEVEL = "-O"; SWIFT_COMPILATION_MODE = wholemodule; DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym"; VALIDATE_PRODUCT = YES; ')
    add(f"bc:project:{c}", f"isa = XCBuildConfiguration; buildSettings = {{{common}{extra}}}; name = {c}; ")
    add(f"bc:app:{c}", f"isa = XCBuildConfiguration; buildSettings = {{{app}}}; name = {c}; ")
for k in ["project", "app"]:
    add(f"cl:{k}", f"isa = XCConfigurationList; buildConfigurations = ({oid(f'bc:{k}:Debug')}, {oid(f'bc:{k}:Release')}, ); "
        "defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; ")

pbx = ("// !$*UTF8*$!\n{\n\tarchiveVersion = 1;\n\tclasses = {\n\t};\n\tobjectVersion = 77;\n\tobjects = {\n"
       + "\n".join(objects) + f"\n\t}};\n\trootObject = {oid('project')} /* project */;\n}}\n")
ref = f'BuildableIdentifier = "primary" BlueprintIdentifier = "{oid("target:app")}" BuildableName = "Chaoz.app" BlueprintName = "Chaoz" ReferencedContainer = "container:ChaozMobile.xcodeproj"'
scheme = f'''<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "2730" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "YES" buildForProfiling = "YES" buildForArchiving = "YES" buildForAnalyzing = "YES">
            <BuildableReference {ref}></BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" shouldUseLaunchSchemeArgsEnv = "YES"></TestAction>
   <LaunchAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" launchStyle = "0" useCustomWorkingDirectory = "NO" ignoresPersistentStateOnLaunch = "NO" debugDocumentVersioning = "YES" debugServiceExtension = "internal" allowLocationSimulation = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0"><BuildableReference {ref}></BuildableReference></BuildableProductRunnable>
   </LaunchAction>
   <ArchiveAction buildConfiguration = "Release" revealArchiveInOrganizer = "YES"></ArchiveAction>
</Scheme>
'''
(OUT / "xcshareddata/xcschemes").mkdir(parents=True, exist_ok=True)
(OUT / "project.pbxproj").write_text(pbx)
(OUT / "xcshareddata/xcschemes/Chaoz.xcscheme").write_text(scheme)
print(f"wrote {OUT.relative_to(ROOT)}")

#!/usr/bin/env python3
"""Writes app/ChaozMobile/App/ChaozMobile.xcodeproj, the project of the iOS app (F112, ADR-048).

The code is in the Swift package app/ChaozMobile. The project has three targets with their
settings and entitlements: the app (ChaozMobileUI), the share extension, and the widget extension
(both ChaozCapture, F114). The app embeds the two extensions. Change this script, not the
project, and run it again:
    python3 scripts/ios-project.py
The ids come from the names, so the project is the same each time. The project signs
automatically for a development build. scripts/build-ios.sh signs the archive by hand with the
App Store profiles in CHAOZ_PROFILE_APP, CHAOZ_PROFILE_SHARE, and CHAOZ_PROFILE_WIDGETS, and sets
the version and the build number (F116).
"""
import hashlib
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "app/ChaozMobile/App/ChaozMobile.xcodeproj"
TEAM = "6X9SR4MVJ7"
BUNDLE = "at.73c.chaoz"
# scripts/build-ios.sh sets the version of scripts/version.py; this is the one of a local build.
VERSION = "0.1.0"
DEPLOY = "27.0"


def oid(name):
    return hashlib.md5(name.encode()).hexdigest()[:24].upper()


objects = []


def add(key, body):
    objects.append(f"\t\t{oid(key)} /* {key} */ = {{{body}}};")


def ids(keys):
    return "".join(f"{oid(k)}, " for k in keys)


def ref(path, kind, name=None):
    """A file reference in the folder App; gives its key."""
    key = f"ref:{path}"
    label = f"name = {name}; " if name else ""
    add(key, f'isa = PBXFileReference; lastKnownFileType = {kind}; {label}path = {path}; sourceTree = "<group>"; ')
    return key


# The targets: name, product type, product file, bundle id, package product, the files of the folder
# App (sources, other files), the resources, and the build settings of the target.
APP_SETTINGS = (
    "ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon; CODE_SIGN_ENTITLEMENTS = Chaoz.entitlements; "
    # No ITSAppUsesNonExemptEncryption: the TLS of the core (rustls) is not the encryption of iOS, so the
    # key cannot be NO. App Store Connect asks the questions for each build (AppStore/README.md).
    'PROVISIONING_PROFILE_SPECIFIER = "$(CHAOZ_PROFILE_APP)"; '
    "INFOPLIST_FILE = Info.plist; INFOPLIST_KEY_CFBundleDisplayName = chaoz; "
    'INFOPLIST_KEY_LSApplicationCategoryType = "public.app-category.productivity"; '
    "INFOPLIST_KEY_UIApplicationSceneManifest_Generation = YES; INFOPLIST_KEY_UIApplicationSupportsIndirectInputEvents = YES; "
    "INFOPLIST_KEY_UILaunchScreen_Generation = YES; "
    '"INFOPLIST_KEY_UISupportedInterfaceOrientations_iPad" = "UIInterfaceOrientationPortrait UIInterfaceOrientationPortraitUpsideDown UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight"; '
    '"INFOPLIST_KEY_UISupportedInterfaceOrientations_iPhone" = "UIInterfaceOrientationPortrait UIInterfaceOrientationLandscapeLeft UIInterfaceOrientationLandscapeRight"; '
    'LD_RUNPATH_SEARCH_PATHS = ("$(inherited)", "@executable_path/Frameworks", ); '
)
EXT_SETTINGS = 'LD_RUNPATH_SEARCH_PATHS = ("$(inherited)", "@executable_path/Frameworks", "@executable_path/../../Frameworks", ); SKIP_INSTALL = YES; '
TARGETS = [
    dict(key="app", name="Chaoz", type="com.apple.product-type.application", product="Chaoz.app", wrapper="wrapper.application",
         bundle=BUNDLE, package="ChaozMobileUI", sources=["ChaozApp.swift"], files=["Chaoz.entitlements", "Info.plist"],
         settings=APP_SETTINGS),
    dict(key="share", name="ChaozShare", type="com.apple.product-type.app-extension", product="ChaozShare.appex",
         wrapper='"wrapper.app-extension"', bundle=f"{BUNDLE}.share", package="ChaozCapture",
         sources=["Share/ShareController.swift"], files=["Share/Share.entitlements", "Share/Info.plist"],
         settings=("CODE_SIGN_ENTITLEMENTS = Share/Share.entitlements; INFOPLIST_FILE = Share/Info.plist; "
                   'PROVISIONING_PROFILE_SPECIFIER = "$(CHAOZ_PROFILE_SHARE)"; '
                   'INFOPLIST_KEY_CFBundleDisplayName = chaoz; ' + EXT_SETTINGS)),
    dict(key="widgets", name="ChaozWidgets", type="com.apple.product-type.app-extension", product="ChaozWidgets.appex",
         wrapper='"wrapper.app-extension"', bundle=f"{BUNDLE}.widgets", package="ChaozCapture",
         sources=["Widgets/ChaozWidgets.swift"], files=["Widgets/Widgets.entitlements", "Widgets/Info.plist"],
         settings=("CODE_SIGN_ENTITLEMENTS = Widgets/Widgets.entitlements; INFOPLIST_FILE = Widgets/Info.plist; "
                   'PROVISIONING_PROFILE_SPECIFIER = "$(CHAOZ_PROFILE_WIDGETS)"; '
                   'INFOPLIST_KEY_CFBundleDisplayName = chaoz; ' + EXT_SETTINGS)),
]
KINDS = {".swift": "sourcecode.swift", ".plist": "text.plist.xml", ".entitlements": "text.plist.entitlements"}

# The fonts of the Mac app, as a folder in the bundle of the app (Fonts.register of ChaozMobileUI).
add("ref:Fonts", 'isa = PBXFileReference; lastKnownFileType = folder; name = Fonts; path = ../../Chaoz/Resources/Fonts; sourceTree = "<group>"; ')
add("bf:Fonts", f"isa = PBXBuildFile; fileRef = {oid('ref:Fonts')}; ")
# The chime of a reminder (F107, F115): a notification sound must be in the bundle of the app.
add("ref:Reminder.wav", 'isa = PBXFileReference; lastKnownFileType = audio.wav; name = Reminder.wav; path = ../../Chaoz/Resources/Reminder.wav; sourceTree = "<group>"; ')
add("bf:Reminder.wav", f"isa = PBXBuildFile; fileRef = {oid('ref:Reminder.wav')}; ")
# The icon from AppIcon.svg (scripts/ios-icon.mjs), and the privacy manifest of each bundle (F116).
add("ref:Assets.xcassets", 'isa = PBXFileReference; lastKnownFileType = folder.assetcatalog; path = Assets.xcassets; sourceTree = "<group>"; ')
add("bf:Assets.xcassets", f"isa = PBXBuildFile; fileRef = {oid('ref:Assets.xcassets')}; ")
add("ref:PrivacyInfo.xcprivacy", 'isa = PBXFileReference; lastKnownFileType = text.xml; path = PrivacyInfo.xcprivacy; sourceTree = "<group>"; ')
add("ref:AppIcon.svg", 'isa = PBXFileReference; lastKnownFileType = text.xml; path = AppIcon.svg; sourceTree = "<group>"; ')
add("pkg:mobile", "isa = XCLocalSwiftPackageReference; relativePath = ..; ")

main_children = []
products = []
for t in TARGETS:
    k = t["key"]
    for path in t["sources"] + t["files"]:
        name = path.split("/")[-1] if "/" in path else None
        main_children.append(ref(path, KINDS[pathlib.Path(path).suffix], name))
    for path in t["sources"]:
        add(f"bf:{path}", f"isa = PBXBuildFile; fileRef = {oid('ref:' + path)}; ")
    pkg = t["package"]
    add(f"pd:{k}:{pkg}", f"isa = XCSwiftPackageProductDependency; package = {oid('pkg:mobile')}; productName = {pkg}; ")
    add(f"bf:{k}:pkg:{pkg}", f"isa = PBXBuildFile; productRef = {oid(f'pd:{k}:{pkg}')}; ")
    add(f"ref:{k}", f"isa = PBXFileReference; explicitFileType = {t['wrapper']}; includeInIndex = 0; path = {t['product']}; sourceTree = BUILT_PRODUCTS_DIR; ")
    products.append(f"ref:{k}")
    add(f"ph:{k}:src", f"isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = ({ids('bf:' + p for p in t['sources'])}); runOnlyForDeploymentPostprocessing = 0; ")
    add(f"ph:{k}:fw", f"isa = PBXFrameworksBuildPhase; buildActionMask = 2147483647; files = ({oid(f'bf:{k}:pkg:{pkg}')}, ); runOnlyForDeploymentPostprocessing = 0; ")
    add(f"bf:{k}:PrivacyInfo.xcprivacy", f"isa = PBXBuildFile; fileRef = {oid('ref:PrivacyInfo.xcprivacy')}; ")
    res = (["bf:Fonts", "bf:Reminder.wav", "bf:Assets.xcassets"] if k == "app" else []) + [f"bf:{k}:PrivacyInfo.xcprivacy"]
    add(f"ph:{k}:res", f"isa = PBXResourcesBuildPhase; buildActionMask = 2147483647; files = ({ids(res)}); runOnlyForDeploymentPostprocessing = 0; ")

# The app embeds the extensions in PlugIns and builds them first.
exts = [t for t in TARGETS if t["key"] != "app"]
for t in exts:
    k = t["key"]
    add(f"bf:embed:{k}", f"isa = PBXBuildFile; fileRef = {oid('ref:' + k)}; settings = {{ATTRIBUTES = (RemoveHeadersOnCopy, ); }}; ")
    add(f"proxy:{k}", f"isa = PBXContainerItemProxy; containerPortal = {oid('project')}; proxyType = 1; remoteGlobalIDString = {oid('target:' + k)}; remoteInfo = {t['name']}; ")
    add(f"dep:{k}", f"isa = PBXTargetDependency; target = {oid('target:' + k)}; targetProxy = {oid('proxy:' + k)}; ")
add("ph:app:embed", f'isa = PBXCopyFilesBuildPhase; buildActionMask = 2147483647; dstPath = ""; dstSubfolderSpec = 13; '
    f'files = ({ids("bf:embed:" + t["key"] for t in exts)}); name = "Embed Foundation Extensions"; runOnlyForDeploymentPostprocessing = 0; ')

for t in TARGETS:
    k = t["key"]
    phases = [f"ph:{k}:src", f"ph:{k}:fw", f"ph:{k}:res"] + (["ph:app:embed"] if k == "app" else [])
    deps = [f"dep:{e['key']}" for e in exts] if k == "app" else []
    pkg = oid(f"pd:{k}:{t['package']}")
    add(f"target:{k}",
        f"isa = PBXNativeTarget; buildConfigurationList = {oid('cl:' + k)}; buildPhases = ({ids(phases)}); "
        f"buildRules = (); dependencies = ({ids(deps)}); name = {t['name']}; packageProductDependencies = ({pkg}, ); "
        f'productName = {t["name"]}; productReference = {oid("ref:" + k)}; productType = "{t["type"]}"; ')

main_children += ["ref:Fonts", "ref:Reminder.wav", "ref:Assets.xcassets", "ref:PrivacyInfo.xcprivacy", "ref:AppIcon.svg", "group:products"]
add("group:main", f'isa = PBXGroup; children = ({ids(main_children)}); sourceTree = "<group>"; ')
add("group:products", f'isa = PBXGroup; children = ({ids(products)}); name = Products; sourceTree = "<group>"; ')
add("project",
    f"isa = PBXProject; attributes = {{BuildIndependentTargetsInParallel = 1; LastSwiftUpdateCheck = 2730; LastUpgradeCheck = 2730; }}; "
    f'buildConfigurationList = {oid("cl:project")}; compatibilityVersion = "Xcode 15.0"; developmentRegion = en; hasScannedForEncodings = 0; '
    f"knownRegions = (en, Base, ); mainGroup = {oid('group:main')}; packageReferences = ({oid('pkg:mobile')}, ); "
    f'productRefGroup = {oid("group:products")}; projectDirPath = ""; projectRoot = ""; targets = ({ids("target:" + t["key"] for t in TARGETS)}); ')

common = (f"ALWAYS_SEARCH_USER_PATHS = NO; CODE_SIGN_STYLE = Automatic; DEVELOPMENT_TEAM = {TEAM}; IPHONEOS_DEPLOYMENT_TARGET = {DEPLOY}; "
          'SDKROOT = iphoneos; SWIFT_VERSION = 5.0; TARGETED_DEVICE_FAMILY = "1,2"; '
          # The core has an arm64 slice only for the Simulator (scripts/build-swift-core.sh).
          '"EXCLUDED_ARCHS[sdk=iphonesimulator*]" = x86_64; ')
for c in ["Debug", "Release"]:
    extra = ('ONLY_ACTIVE_ARCH = YES; ENABLE_TESTABILITY = YES; SWIFT_OPTIMIZATION_LEVEL = "-Onone"; DEBUG_INFORMATION_FORMAT = dwarf; '
             if c == "Debug" else 'SWIFT_OPTIMIZATION_LEVEL = "-O"; SWIFT_COMPILATION_MODE = wholemodule; DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym"; VALIDATE_PRODUCT = YES; ')
    add(f"bc:project:{c}", f"isa = XCBuildConfiguration; buildSettings = {{{common}{extra}}}; name = {c}; ")
    for t in TARGETS:
        target = (f"CURRENT_PROJECT_VERSION = 1; GENERATE_INFOPLIST_FILE = YES; MARKETING_VERSION = {VERSION}; "
                  f"PRODUCT_BUNDLE_IDENTIFIER = {t['bundle']}; PRODUCT_NAME = {t['name']}; {t['settings']}")
        add(f"bc:{t['key']}:{c}", f"isa = XCBuildConfiguration; buildSettings = {{{target}}}; name = {c}; ")
for k in ["project"] + [t["key"] for t in TARGETS]:
    add(f"cl:{k}", f"isa = XCConfigurationList; buildConfigurations = ({oid(f'bc:{k}:Debug')}, {oid(f'bc:{k}:Release')}, ); "
        "defaultConfigurationIsVisible = 0; defaultConfigurationName = Release; ")

pbx = ("// !$*UTF8*$!\n{\n\tarchiveVersion = 1;\n\tclasses = {\n\t};\n\tobjectVersion = 77;\n\tobjects = {\n"
       + "\n".join(objects) + f"\n\t}};\n\trootObject = {oid('project')} /* project */;\n}}\n")
app_ref = f'BuildableIdentifier = "primary" BlueprintIdentifier = "{oid("target:app")}" BuildableName = "Chaoz.app" BlueprintName = "Chaoz" ReferencedContainer = "container:ChaozMobile.xcodeproj"'
scheme = f'''<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "2730" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "YES" buildForProfiling = "YES" buildForArchiving = "YES" buildForAnalyzing = "YES">
            <BuildableReference {app_ref}></BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" shouldUseLaunchSchemeArgsEnv = "YES"></TestAction>
   <LaunchAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" launchStyle = "0" useCustomWorkingDirectory = "NO" ignoresPersistentStateOnLaunch = "NO" debugDocumentVersioning = "YES" debugServiceExtension = "internal" allowLocationSimulation = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0"><BuildableReference {app_ref}></BuildableReference></BuildableProductRunnable>
   </LaunchAction>
   <ArchiveAction buildConfiguration = "Release" revealArchiveInOrganizer = "YES"></ArchiveAction>
</Scheme>
'''
(OUT / "xcshareddata/xcschemes").mkdir(parents=True, exist_ok=True)
(OUT / "project.pbxproj").write_text(pbx)
(OUT / "xcshareddata/xcschemes/Chaoz.xcscheme").write_text(scheme)
print(f"wrote {OUT.relative_to(ROOT)}")

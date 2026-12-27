// Ported from react-native-image-picker/react-native-image-picker ios/ImagePickerManager.mm and
// ios/ImagePickerUtils.mm @ v8.3.1 (61c0cd41f6f18e24743fc117b6191f7e455d2e61): the PHPicker path.
// Copyright (c) 2015 Johan du Toit and contributors. MIT, see third_party/react-native-community/LICENSE-IMAGE-PICKER.
// Kept: `makeConfigurationFromOptions` (selection limit, images / videos / mixed filter, representation mode),
// `picker:didFinishPicking:` (dismiss, the once-only guard, no results = cancel, one file representation per result,
// live photos as images, a dispatch group answering in pick order, a failed item failing the pick),
// `mapVideoToAsset`'s copy into the temporary directory (used for images too), `getFileTypeFromUrl`, and
// `presentationControllerDidDismiss` as a cancel. Dropped: UIImagePickerController and the camera, permissions and
// `includeExtra` (PHAsset fields), image re-encoding (resize, quality, `extractImageData`, `mapImageToAsset`: the
// picked file is copied as it is, as expo-image-picker's default), base64, mp4 conversion, file sizes, dimensions,
// durations, the TurboModule. Added: answers to Rust by token; copies under tmp/parallax-picked/ with unique names.

#import <PhotosUI/PhotosUI.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <objc/runtime.h>

#include <vector>

#import "ParallaxSystem.h"

/// src/files.rs's `ImageKinds` as the picker's `mediaType` option. To add a kind: a row, and its number in src/ios.rs.
static NSString *const ParallaxMediaTypes[] = {@"photo", @"video", @"mixed"};

@interface ParallaxImagePicker : NSObject <PHPickerViewControllerDelegate>
@property (nonatomic, assign) uint64_t token;
@property (nonatomic, strong) NSDictionary *options;
@property (nonatomic, assign) BOOL photoSelected;
@end

@implementation ParallaxImagePicker

+ (PHPickerConfiguration *)makeConfigurationFromOptions:(NSDictionary *)options
{
    PHPickerConfiguration *configuration = [[PHPickerConfiguration alloc] init];

    if ([[options objectForKey:@"assetRepresentationMode"] isEqualToString:@"current"]) {
        configuration.preferredAssetRepresentationMode = PHPickerConfigurationAssetRepresentationModeCurrent;
    }
    else if ([[options objectForKey:@"assetRepresentationMode"] isEqualToString:@"compatible"]) {
        configuration.preferredAssetRepresentationMode = PHPickerConfigurationAssetRepresentationModeCompatible;
    }
    else {
       configuration.preferredAssetRepresentationMode = PHPickerConfigurationAssetRepresentationModeAutomatic;
    }

    configuration.selectionLimit = [options[@"selectionLimit"] integerValue];

    if ([options[@"mediaType"] isEqualToString:@"video"]) {
        configuration.filter = [PHPickerFilter videosFilter];
    } else if ([options[@"mediaType"] isEqualToString:@"photo"]) {
        configuration.filter = [PHPickerFilter imagesFilter];
    } else if ([options[@"mediaType"] isEqualToString:@"mixed"]) {
        configuration.filter = [PHPickerFilter anyFilterMatchingSubfilters: @[PHPickerFilter.imagesFilter, PHPickerFilter.videosFilter]];
    }
    return configuration;
}

+ (NSString *) getFileTypeFromUrl:(NSURL *)url {
    // Parallax: UTType in place of the deprecated UTTypeCreatePreferredIdentifierForTag pair.
    return [UTType typeWithFilenameExtension:url.pathExtension].preferredMIMEType;
}

/// `mapVideoToAsset`'s copy: the provider's file goes away after its handler, so it is copied under tmp.
- (NSDictionary *)mapFileToAsset:(NSURL *)url error:(NSError **)error {
    // Parallax: a provider that fails to load hands no URL, and appending a nil name raises.
    if (url == nil) {
        return nil;
    }
    NSString *fileName = [url lastPathComponent];
    NSString *directory = [[NSTemporaryDirectory() stringByStandardizingPath] stringByAppendingPathComponent:@"parallax-picked"];
    NSString *unique = [[[NSUUID UUID] UUIDString] stringByAppendingPathComponent:fileName];
    NSURL *destinationURL = [NSURL fileURLWithPath:[directory stringByAppendingPathComponent:unique]];
    NSFileManager *fileManager = [NSFileManager defaultManager];
    if (![fileManager createDirectoryAtURL:[destinationURL URLByDeletingLastPathComponent]
               withIntermediateDirectories:YES attributes:nil error:error]) {
        return nil;
    }
    if (![fileManager copyItemAtURL:url toURL:destinationURL error:error]) {
        return nil;
    }
    NSMutableDictionary *response = [[NSMutableDictionary alloc] init];
    response[@"fileName"] = fileName;
    response[@"uri"] = destinationURL.path;
    response[@"type"] = [ParallaxImagePicker getFileTypeFromUrl:destinationURL] ?: [NSNull null];
    return response;
}

- (void)answerCancel
{
  parallax_system_answer_files(self.token, 0, nullptr, nullptr, nullptr);
}

- (void)picker:(PHPickerViewController *)picker didFinishPicking:(NSArray<PHPickerResult *> *)results
{
    // Parallax: the answer also waits for the dismissal, so the app's next presentation never meets it in progress.
    dispatch_group_t completionGroup = dispatch_group_create();
    dispatch_group_enter(completionGroup);
    [picker dismissViewControllerAnimated:YES completion:^{
        dispatch_group_leave(completionGroup);
    }];

    if (self.photoSelected == YES) {
        return;
    }
    self.photoSelected = YES;

    if (results.count == 0) {
        dispatch_group_notify(completionGroup, dispatch_get_main_queue(), ^{
            [self answerCancel];
        });
        return;
    }

    NSMutableArray<NSDictionary *> *assets = [[NSMutableArray alloc] initWithCapacity:results.count];
    for (int i = 0; i < results.count; i++) {
        [assets addObject:(NSDictionary *)[NSNull null]];
    }

    [results enumerateObjectsUsingBlock:^(PHPickerResult *result, NSUInteger index, BOOL *stop) {
        NSItemProvider *provider = result.itemProvider;

        dispatch_group_enter(completionGroup);

        if ([provider hasItemConformingToTypeIdentifier:UTTypeImage.identifier]) {
            NSString *identifier = provider.registeredTypeIdentifiers.firstObject;
            // Matches both com.apple.live-photo-bundle and com.apple.private.live-photo-bundle
            if ([identifier containsString:@"live-photo-bundle"]) {
                // Handle live photos
                identifier = UTTypeImage.identifier;
            }

            [provider loadFileRepresentationForTypeIdentifier:identifier completionHandler:^(NSURL * _Nullable url, NSError * _Nullable error) {
                NSDictionary *mappedAsset = [self mapFileToAsset:url error:nil];
                if (nil != mappedAsset) {
                    // Parallax: the handlers run on background queues at once; the array is not thread safe.
                    @synchronized (assets) {
                        assets[index] = mappedAsset;
                    }
                }
                dispatch_group_leave(completionGroup);
            }];
        } else if ([provider hasItemConformingToTypeIdentifier:UTTypeMovie.identifier]) {
            [provider loadFileRepresentationForTypeIdentifier:UTTypeMovie.identifier completionHandler:^(NSURL * _Nullable url, NSError * _Nullable error) {
                NSDictionary *mappedAsset = [self mapFileToAsset:url error:nil];
                if (nil != mappedAsset) {
                    // Parallax: the handlers run on background queues at once; the array is not thread safe.
                    @synchronized (assets) {
                        assets[index] = mappedAsset;
                    }
                }
                dispatch_group_leave(completionGroup);
            }];
        } else {
            // The provider didn't have an item matching photo or video (fails on M1 Mac Simulator)
            dispatch_group_leave(completionGroup);
        }
    }];

    dispatch_group_notify(completionGroup, dispatch_get_main_queue(), ^{
        //  mapVideoToAsset can fail and return nil, leaving asset NSNull.
        for (NSDictionary *asset in assets) {
            if ([asset isEqual:[NSNull null]]) {
                parallax_system_answer_failed(self.token, "a picked item could not be copied");
                return;
            }
        }

        std::vector<const char *> paths, names, mimes;
        for (NSDictionary *asset in assets) {
            paths.push_back([asset[@"uri"] UTF8String]);
            names.push_back([asset[@"fileName"] UTF8String]);
            id type = asset[@"type"];
            mimes.push_back(type == [NSNull null] ? nullptr : [type UTF8String]);
        }
        parallax_system_answer_files(self.token, assets.count, paths.data(), names.data(), mimes.data());
    });
}

@end

static char ParallaxImagePickerKey;

/// Shows the photo picker over `view`: `kind` is a ParallaxMediaTypes row, `limit` 0 is no limit.
extern "C" bool parallax_system_pick_images(uint64_t token, UIView *view, uint8_t kind, int64_t limit,
                                               CGRect anchor)
{
  if (kind >= sizeof(ParallaxMediaTypes) / sizeof(ParallaxMediaTypes[0])) {
    parallax_system_answer_failed(token, "unknown media kind");
    return true;
  }
  ParallaxImagePicker *delegate = [ParallaxImagePicker new];
  delegate.token = token;
  delegate.options = @{@"mediaType" : ParallaxMediaTypes[kind], @"selectionLimit" : @(limit)};
  PHPickerViewController *picker =
      [[PHPickerViewController alloc] initWithConfiguration:[ParallaxImagePicker makeConfigurationFromOptions:delegate.options]];
  picker.delegate = delegate;
  // The picker holds its delegate weakly: it keeps this one alive.
  objc_setAssociatedObject(picker, &ParallaxImagePickerKey, delegate, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  __weak ParallaxImagePicker *weakDelegate = delegate;
  return ParallaxPresent(picker, view, anchor, ^{
    // `presentationControllerDidDismiss`: swiped away.
    ParallaxImagePicker *strong = weakDelegate;
    if (strong != nil && !strong.photoSelected) {
      strong.photoSelected = YES;
      [strong answerCancel];
    }
  });
}

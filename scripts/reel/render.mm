// Small offline Metal host. Input is an RGBA atlas followed by packed frames.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <vector>
#include <cstdio>

static void check(bool ok, NSString *why) {
    if (!ok) { NSLog(@"%@", why); exit(1); }
}
int main(int argc, char **argv) {
    @autoreleasepool {
        check(argc==4, @"render shader.metal width samples");
        int w=atoi(argv[2]), h=w*5/4, spp=atoi(argv[3]);
        id<MTLDevice> device=MTLCreateSystemDefaultDevice();
        check(device!=nil, @"Metal GPU unavailable");
        NSError *error=nil;
        NSString *src=[NSString stringWithContentsOfFile:@(argv[1]) encoding:NSUTF8StringEncoding error:&error];
        check(src!=nil,error.localizedDescription);
        auto lib=[device newLibraryWithSource:src options:nil error:&error];
        check(lib!=nil,error.localizedDescription);
        auto kernel=[device newComputePipelineStateWithFunction:[lib newFunctionWithName:@"draw"] error:&error];
        check(kernel!=nil,error.localizedDescription);
        auto q=[device newCommandQueue];
        auto desc=[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
            width:4096 height:4096 mipmapped:YES];
        desc.storageMode=MTLStorageModeShared;
        auto atlas=[device newTextureWithDescriptor:desc];
        std::vector<unsigned char> pixels(4096*4096*4);
        check(fread(pixels.data(),pixels.size(),1,stdin)==1,@"Missing atlas");
        [atlas replaceRegion:MTLRegionMake2D(0,0,4096,4096) mipmapLevel:0 withBytes:pixels.data() bytesPerRow:4096*4];
        auto cmd=[q commandBuffer];
        auto blit=[cmd blitCommandEncoder];
        [blit generateMipmapsForTexture:atlas];
        [blit endEncoding];
        [cmd commit];
        auto out=[device newBufferWithLength:w*h*4 options:MTLResourceStorageModeShared];
        float header[16];
        while(fread(header,sizeof(header),1,stdin)==1) {
            @autoreleasepool {
                int n=int(header[0]);
                header[1]=w; header[2]=h; header[3]=spp;
                auto scene=[device newBufferWithLength:(n ? n : 1)*32*sizeof(float) options:MTLResourceStorageModeShared];
                check(!n || fread(scene.contents,scene.length,1,stdin)==1,@"Truncated frame");
                auto cb=[q commandBuffer];
                auto compute=[cb computeCommandEncoder];
                [compute setComputePipelineState:kernel];
                [compute setBytes:header length:sizeof(header) atIndex:0];
                [compute setBuffer:scene offset:0 atIndex:1];
                [compute setBuffer:out offset:0 atIndex:2];
                [compute setTexture:atlas atIndex:0];
                [compute dispatchThreads:MTLSizeMake(w,h,1) threadsPerThreadgroup:MTLSizeMake(16,8,1)];
                [compute endEncoding];
                [cb commit];
                [cb waitUntilCompleted];
                check(cb.status==MTLCommandBufferStatusCompleted,cb.error.localizedDescription);
                check(fwrite(out.contents,out.length,1,stdout)==1,@"Frame output failed");
            }
        }
    }
}

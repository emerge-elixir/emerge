#include <math.h>
#include <sys/stat.h>
#include <sys/sysmacros.h>
#include <vulkan/vulkan.h>
static const uint32_t sample_spv[] =
#include "sample.inc"
    ;
#define sample_spv_len sizeof(sample_spv)
#define VK(call)                                                               \
  do {                                                                         \
    VkResult e = (call);                                                       \
    if (e) {                                                                   \
      fprintf(stderr, "%s => %d\n", #call, e);                                 \
      abort();                                                                 \
    }                                                                          \
  } while (0)
#include <va/va_drm.h>
#include <va/va_drmcommon.h>
#ifdef NDEBUG
#error "Build this checkpoint with assertions enabled"
#endif
#include <assert.h>
#include <fcntl.h>
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/hwcontext_drm.h>
#include <libavutil/hwcontext_vaapi.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
static double clip(double x, int n) { return fmin(fmax(x, 0), n); }
static enum AVPixelFormat pixel(AVCodecContext *c,
                                const enum AVPixelFormat *f) {
  (void)c;
  for (; *f != AV_PIX_FMT_NONE; ++f)
    if (*f == AV_PIX_FMT_VAAPI)
      return *f;
  return AV_PIX_FMT_NONE;
}
int main(int argc, char **argv) {
  assert(argc == 3);
  AVFormatContext *f = NULL;
  assert(avformat_open_input(&f, argv[1], NULL, NULL) == 0);
  assert(avformat_find_stream_info(f, NULL) >= 0);
  AVCodecParameters *p = f->streams[0]->codecpar;
  const AVCodec *codec = avcodec_find_decoder(p->codec_id);
  AVCodecContext *c = avcodec_alloc_context3(codec);
  avcodec_parameters_to_context(c, p);
  assert(av_hwdevice_ctx_create(&c->hw_device_ctx, AV_HWDEVICE_TYPE_VAAPI,
                                argv[2], NULL, 0) == 0);
  c->get_format = pixel;
  assert(avcodec_open2(c, codec, NULL) == 0);
  AVPacket *pk = av_packet_alloc();
  AVFrame *hw = av_frame_alloc(), *sw = av_frame_alloc();
  for (int n = 0; n < 36; n++) {
    av_frame_unref(hw);
    while (avcodec_receive_frame(c, hw) == AVERROR(EAGAIN)) {
      assert(av_read_frame(f, pk) >= 0);
      assert(avcodec_send_packet(c, pk) == 0);
      av_packet_unref(pk);
    }
    assert(hw->format == AV_PIX_FMT_VAAPI);
  }
  AVVAAPIDeviceContext *va =
      ((AVHWDeviceContext *)c->hw_device_ctx->data)->hwctx;
  VADRMPRIMESurfaceDescriptor d;
  int rv = vaExportSurfaceHandle(
      va->display, (uintptr_t)hw->data[3],
      VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
      VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_COMPOSED_LAYERS, &d);
  assert(rv == 0);
  fprintf(stderr,
          "export %dx%d frame %dx%d mod %lx fd %d objects %u, %u layers %u "
          "planes\n",
          d.width, d.height, hw->width, hw->height,
          d.objects[0].drm_format_modifier, d.objects[0].fd, d.num_objects,
          d.num_layers, d.layers[0].num_planes);
  assert(vaSyncSurface(va->display, (uintptr_t)hw->data[3]) ==
         VA_STATUS_SUCCESS);
  assert(d.num_objects == 1 && d.num_layers == 1 &&
         d.layers[0].num_planes == 2 && d.fourcc == VA_FOURCC_NV12 &&
         d.layers[0].object_index[0] == 0 && d.layers[0].object_index[1] == 0);
  VkInstance i;
  VkApplicationInfo a = {.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO,
                         .apiVersion = VK_API_VERSION_1_2};
  VK(vkCreateInstance(
      &(VkInstanceCreateInfo){.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
                              .pApplicationInfo = &a},
      NULL, &i));
  struct stat node;
  assert(stat(argv[2], &node) == 0 && S_ISCHR(node.st_mode));
  uint32_t count = 0;
  VK(vkEnumeratePhysicalDevices(i, &count, NULL));
  assert(count);
  VkPhysicalDevice devices[count], pd = VK_NULL_HANDLE;
  VK(vkEnumeratePhysicalDevices(i, &count, devices));
  for (uint32_t n = 0; n < count; n++) {
    VkPhysicalDeviceDrmPropertiesEXT drm = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRM_PROPERTIES_EXT};
    VkPhysicalDeviceProperties2 p = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2, .pNext = &drm};
    vkGetPhysicalDeviceProperties2(devices[n], &p);
    if (drm.hasRender && drm.renderMajor == major(node.st_rdev) &&
        drm.renderMinor == minor(node.st_rdev)) {
      pd = devices[n];
      break;
    }
  }
  assert(pd);
  uint32_t qf = 0;
  uint32_t nf = 0;
  vkGetPhysicalDeviceQueueFamilyProperties(pd, &nf, NULL);
  VkQueueFamilyProperties fam[nf];
  vkGetPhysicalDeviceQueueFamilyProperties(pd, &nf, fam);
  while (qf < nf && !(fam[qf].queueFlags & VK_QUEUE_COMPUTE_BIT))
    qf++;
  assert(qf < nf);
  const char *ext[] = {
      "VK_KHR_external_memory_fd", "VK_EXT_external_memory_dma_buf",
      "VK_EXT_image_drm_format_modifier", "VK_EXT_queue_family_foreign"};
  float priority = 1;
  VkDevice dev;
  VK(vkCreateDevice(
      pd,
      &(VkDeviceCreateInfo){
          .sType = VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,
          .pNext =
              &(VkPhysicalDeviceSamplerYcbcrConversionFeatures){
                  .sType =
                      VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SAMPLER_YCBCR_CONVERSION_FEATURES,
                  .samplerYcbcrConversion = 1},
          .queueCreateInfoCount = 1,
          .pQueueCreateInfos =
              &(VkDeviceQueueCreateInfo){
                  .sType = VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
                  .queueCount = 1,
                  .queueFamilyIndex = qf,
                  .pQueuePriorities = &priority},
          .enabledExtensionCount = 4,
          .ppEnabledExtensionNames = ext},
      NULL, &dev));
  VkQueue q;
  vkGetDeviceQueue(dev, qf, 0, &q);
  VkFormat format = VK_FORMAT_G8_B8R8_2PLANE_420_UNORM;
  VkSubresourceLayout planes[2];
  for (int n = 0; n < 2; n++)
    planes[n] = (VkSubresourceLayout){.offset = d.layers[0].offset[n],
                                      .rowPitch = d.layers[0].pitch[n]};
  VkImage image;
  VK(vkCreateImage(
      dev,
      &(VkImageCreateInfo){
          .sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
          .pNext =
              &(VkExternalMemoryImageCreateInfo){
                  .sType = VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO,
                  .handleTypes = VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT,
                  .pNext =
                      &(VkImageDrmFormatModifierExplicitCreateInfoEXT){
                          .sType =
                              VK_STRUCTURE_TYPE_IMAGE_DRM_FORMAT_MODIFIER_EXPLICIT_CREATE_INFO_EXT,
                          .drmFormatModifier = d.objects[0].drm_format_modifier,
                          .drmFormatModifierPlaneCount = 2,
                          .pPlaneLayouts = planes}},
          .imageType = VK_IMAGE_TYPE_2D,
          .format = format,
          .extent = {d.width, d.height, 1},
          .arrayLayers = 1,
          .mipLevels = 1,
          .samples = 1,
          .tiling = VK_IMAGE_TILING_DRM_FORMAT_MODIFIER_EXT,
          .usage = VK_IMAGE_USAGE_SAMPLED_BIT},
      NULL, &image));
  VkMemoryRequirements req;
  vkGetImageMemoryRequirements(dev, image, &req);
  VkMemoryFdPropertiesKHR fdprops = {
      .sType = VK_STRUCTURE_TYPE_MEMORY_FD_PROPERTIES_KHR};
  VK(((PFN_vkGetMemoryFdPropertiesKHR)vkGetDeviceProcAddr(
      dev, "vkGetMemoryFdPropertiesKHR"))(
      dev, VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT, d.objects[0].fd,
      &fdprops));
  assert(req.size <= d.objects[0].size);
  uint32_t types = req.memoryTypeBits & fdprops.memoryTypeBits;
  assert(types);
  VkDeviceMemory mem;
  VK(vkAllocateMemory(
      dev,
      &(VkMemoryAllocateInfo){
          .sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
          .allocationSize = d.objects[0].size,
          .memoryTypeIndex = __builtin_ctz(types),
          .pNext =
              &(VkImportMemoryFdInfoKHR){
                  .sType = VK_STRUCTURE_TYPE_IMPORT_MEMORY_FD_INFO_KHR,
                  .handleType = VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT,
                  .fd = dup(d.objects[0].fd),
                  .pNext =
                      &(VkMemoryDedicatedAllocateInfo){
                          .sType =
                              VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO,
                          .image = image}}},
      NULL, &mem));
  VK(vkBindImageMemory(dev, image, mem, 0));
  VkSamplerYcbcrConversion yc;
  VK(vkCreateSamplerYcbcrConversion(
      dev,
      &(VkSamplerYcbcrConversionCreateInfo){
          .sType = VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_CREATE_INFO,
          .format = format,
          .ycbcrModel = VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_709,
          .ycbcrRange = VK_SAMPLER_YCBCR_RANGE_ITU_NARROW,
          .xChromaOffset = VK_CHROMA_LOCATION_COSITED_EVEN,
          .yChromaOffset = VK_CHROMA_LOCATION_MIDPOINT,
          .chromaFilter = VK_FILTER_LINEAR},
      NULL, &yc));
  VkSamplerYcbcrConversionInfo yi = {
      .sType = VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_INFO,
      .conversion = yc};
  VkSampler sampler;
  VK(vkCreateSampler(dev,
                     &(VkSamplerCreateInfo){
                         .sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
                         .pNext = &yi,
                         .minFilter = VK_FILTER_LINEAR,
                         .magFilter = VK_FILTER_LINEAR,
                         .addressModeU = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
                         .addressModeV = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
                         .addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE},
                     NULL, &sampler));
  VkImageSubresourceRange range = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
  VkImageView view;
  VK(vkCreateImageView(dev,
                       &(VkImageViewCreateInfo){
                           .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
                           .pNext = &yi,
                           .image = image,
                           .viewType = VK_IMAGE_VIEW_TYPE_2D,
                           .format = format,
                           .subresourceRange = range},
                       NULL, &view));
  VkDeviceSize size = 4ULL * hw->width * hw->height;
  VkBuffer buf;
  VK(vkCreateBuffer(
      dev,
      &(VkBufferCreateInfo){.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
                            .size = size,
                            .usage = VK_BUFFER_USAGE_STORAGE_BUFFER_BIT},
      NULL, &buf));
  vkGetBufferMemoryRequirements(dev, buf, &req);
  VkPhysicalDeviceMemoryProperties props;
  vkGetPhysicalDeviceMemoryProperties(pd, &props);
  uint32_t mt = 0;
  while (mt < props.memoryTypeCount &&
         (!(req.memoryTypeBits & (1u << mt)) ||
          (props.memoryTypes[mt].propertyFlags & 6) != 6))
    mt++;
  assert(mt < props.memoryTypeCount);
  VkDeviceMemory host;
  VK(vkAllocateMemory(
      dev,
      &(VkMemoryAllocateInfo){.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
                              .allocationSize = req.size,
                              .memoryTypeIndex = mt},
      NULL, &host));
  VK(vkBindBufferMemory(dev, buf, host, 0));
  VkDescriptorSetLayoutBinding bindings[2] = {
      {0, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1,
       VK_SHADER_STAGE_COMPUTE_BIT, &sampler},
      {1, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1, VK_SHADER_STAGE_COMPUTE_BIT,
       NULL}};
  VkDescriptorSetLayout layout;
  VK(vkCreateDescriptorSetLayout(
      dev,
      &(VkDescriptorSetLayoutCreateInfo){
          .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
          .bindingCount = 2,
          .pBindings = bindings},
      NULL, &layout));
  VkDescriptorPool pool;
  VkDescriptorPoolSize ps[] = {{VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 8},
                               {VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1}};
  VK(vkCreateDescriptorPool(
      dev,
      &(VkDescriptorPoolCreateInfo){
          .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
          .maxSets = 1,
          .poolSizeCount = 2,
          .pPoolSizes = ps},
      NULL, &pool));
  VkDescriptorSet set;
  VK(vkAllocateDescriptorSets(
      dev,
      &(VkDescriptorSetAllocateInfo){
          .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
          .descriptorPool = pool,
          .descriptorSetCount = 1,
          .pSetLayouts = &layout},
      &set));
  VkDescriptorImageInfo ii = {sampler, view,
                              VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL};
  VkDescriptorBufferInfo bi = {buf, 0, size};
  VkWriteDescriptorSet writes[] = {
      {.sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
       .dstSet = set,
       .dstBinding = 0,
       .descriptorCount = 1,
       .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
       .pImageInfo = &ii},
      {.sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
       .dstSet = set,
       .dstBinding = 1,
       .descriptorCount = 1,
       .descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,
       .pBufferInfo = &bi}};
  vkUpdateDescriptorSets(dev, 2, writes, 0, NULL);
  VkShaderModule shader;
  VK(vkCreateShaderModule(
      dev,
      &(VkShaderModuleCreateInfo){
          .sType = VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO,
          .codeSize = sample_spv_len,
          .pCode = (const uint32_t *)sample_spv},
      NULL, &shader));
  VkPushConstantRange pc = {VK_SHADER_STAGE_COMPUTE_BIT, 0, 16};
  VkPipelineLayout pl;
  VK(vkCreatePipelineLayout(
      dev,
      &(VkPipelineLayoutCreateInfo){
          .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
          .setLayoutCount = 1,
          .pSetLayouts = &layout,
          .pushConstantRangeCount = 1,
          .pPushConstantRanges = &pc},
      NULL, &pl));
  VkPipeline pipe;
  VK(vkCreateComputePipelines(
      dev, VK_NULL_HANDLE, 1,
      &(VkComputePipelineCreateInfo){
          .sType = VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO,
          .layout = pl,
          .stage = {.sType =
                        VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
                    .stage = VK_SHADER_STAGE_COMPUTE_BIT,
                    .pName = "main",
                    .module = shader}},
      NULL, &pipe));
  VkCommandPool cp;
  VK(vkCreateCommandPool(
      dev,
      &(VkCommandPoolCreateInfo){.sType =
                                     VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
                                 .queueFamilyIndex = qf},
      NULL, &cp));
  VkCommandBuffer cmd;
  VK(vkAllocateCommandBuffers(
      dev,
      &(VkCommandBufferAllocateInfo){
          .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
          .commandPool = cp,
          .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY,
          .commandBufferCount = 1},
      &cmd));
  VK(vkBeginCommandBuffer(
      cmd, &(VkCommandBufferBeginInfo){
               .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO}));
  VkImageMemoryBarrier barrier = {
      .sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,
      .oldLayout = VK_IMAGE_LAYOUT_GENERAL,
      .newLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
      .srcQueueFamilyIndex = VK_QUEUE_FAMILY_FOREIGN_EXT,
      .dstQueueFamilyIndex = qf,
      .image = image,
      .subresourceRange = range,
      .dstAccessMask = VK_ACCESS_SHADER_READ_BIT};
  vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,
                       VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT, 0, 0, NULL, 0,
                       NULL, 1, &barrier);
  vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, pipe);
  vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_COMPUTE, pl, 0, 1, &set,
                          0, NULL);
  int params[] = {hw->width, hw->height, d.width, d.height};
  vkCmdPushConstants(cmd, pl, VK_SHADER_STAGE_COMPUTE_BIT, 0, 16, params);
  vkCmdDispatch(cmd, (hw->width + 7) / 8, (hw->height + 7) / 8, 1);
  barrier.oldLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
  barrier.newLayout = VK_IMAGE_LAYOUT_GENERAL;
  barrier.srcQueueFamilyIndex = qf;
  barrier.dstQueueFamilyIndex = VK_QUEUE_FAMILY_FOREIGN_EXT;
  barrier.srcAccessMask = VK_ACCESS_SHADER_READ_BIT;
  barrier.dstAccessMask = 0;
  vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT,
                       VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, 0, 0, NULL, 0,
                       NULL, 1, &barrier);
  VkMemoryBarrier mb = {.sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER,
                        .srcAccessMask = VK_ACCESS_SHADER_WRITE_BIT,
                        .dstAccessMask = VK_ACCESS_HOST_READ_BIT};
  vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT,
                       VK_PIPELINE_STAGE_HOST_BIT, 0, 1, &mb, 0, NULL, 0, NULL);
  VK(vkEndCommandBuffer(cmd));
  VK(vkQueueSubmit(q, 1,
                   &(VkSubmitInfo){.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
                                   .commandBufferCount = 1,
                                   .pCommandBuffers = &cmd},
                   VK_NULL_HANDLE));
  VK(vkQueueWaitIdle(q));
  unsigned char *bytes;
  VK(vkMapMemory(dev, host, 0, size, 0, (void **)&bytes));
  // Verification only. Neither buffer was mapped by the CPU to produce the GPU
  // result.
  assert(av_hwframe_transfer_data(sw, hw, 0) == 0 &&
         sw->format == AV_PIX_FMT_NV12);
  int max = 0, lo = 255, hi = 0;
  uint64_t colored = 0;
  uint64_t total = 0, bad = 0;
  for (int y = 1; y < hw->height - 2; y++)
    for (int x = 0; x < hw->width - 2; x++) {
      int luma = sw->data[0][y * sw->linesize[0] + x];
      lo = luma < lo ? luma : lo;
      hi = luma > hi ? luma : hi;
      double yv = (sw->data[0][y * sw->linesize[0] + x] - 16) / 219.;
      float cx = x * .5, cy = (y - .5) * .5;
      int left = floor(cx), top = floor(cy);
      double uv[2] = {};
      for (int c = 0; c < 2; c++)
        for (int dx = 0; dx < 2; dx++)
          for (int dy = 0; dy < 2; dy++)
            uv[c] += (sw->data[1][(top + dy) * sw->linesize[1] +
                                  (left + dx) * 2 + c] -
                      128) /
                     224. * (dx ? cx - left : 1 - (cx - left)) *
                     (dy ? cy - top : 1 - (cy - top));
      colored += fabs(uv[0]) + fabs(uv[1]) > 0.06;
      double rgb[] = {yv + 1.5748 * uv[1],
                      yv - .187324 * uv[0] - .468124 * uv[1],
                      yv + 1.8556 * uv[0]};
      for (int c = 0; c < 3; c++) {
        int err = abs((int)round(clip(rgb[c], 1) * 255) -
                      bytes[(y * hw->width + x) * 4 + c]);
        if (err > max)
          max = err;
        total += err;
        bad += (err > 3);
      }
    }
  fprintf(stderr,
          "BT709 limited left-sited interior RGB: max absolute channel "
          "difference %d/255, >3: %lu channels, total abs %lu\n",
          max, bad, total);
  fprintf(stderr, "reference luma range %d..%d, colored pixels %lu\n", lo, hi,
          colored);
  assert(hi - lo > 80 && colored > 128);
  vkUnmapMemory(dev, host);
  vkDestroyCommandPool(dev, cp, NULL);
  vkDestroyPipeline(dev, pipe, NULL);
  vkDestroyPipelineLayout(dev, pl, NULL);
  vkDestroyShaderModule(dev, shader, NULL);
  vkDestroyDescriptorPool(dev, pool, NULL);
  vkDestroyDescriptorSetLayout(dev, layout, NULL);
  vkDestroyBuffer(dev, buf, NULL);
  vkFreeMemory(dev, host, NULL);
  vkDestroyImageView(dev, view, NULL);
  vkDestroySampler(dev, sampler, NULL);
  vkDestroySamplerYcbcrConversion(dev, yc, NULL);
  vkDestroyImage(dev, image, NULL);
  vkFreeMemory(dev, mem, NULL);
  vkDestroyDevice(dev, NULL);
  vkDestroyInstance(i, NULL);
  close(d.objects[0].fd);
  av_frame_free(&sw);
  av_frame_free(&hw);
  av_packet_free(&pk);
  avcodec_free_context(&c);
  avformat_close_input(&f);
  return !!bad;
}

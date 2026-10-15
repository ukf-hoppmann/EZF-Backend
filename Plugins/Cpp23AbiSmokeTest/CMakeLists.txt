cmake_minimum_required(VERSION 3.20)
project(Cpp23AbiSmokeTest LANGUAGES CXX)

add_library(Cpp23AbiSmokeTest SHARED src/plugin.cpp)
target_compile_features(Cpp23AbiSmokeTest PRIVATE cxx_std_23)
target_include_directories(Cpp23AbiSmokeTest PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/include")
set_target_properties(Cpp23AbiSmokeTest PROPERTIES
    CXX_STANDARD 23
    CXX_STANDARD_REQUIRED YES
    CXX_EXTENSIONS NO
    OUTPUT_NAME "Cpp23AbiSmokeTest"
    POSITION_INDEPENDENT_CODE YES
)
if(NOT WIN32)
    target_compile_options(Cpp23AbiSmokeTest PRIVATE -Wall -Wextra -Wpedantic)
    set_target_properties(Cpp23AbiSmokeTest PROPERTIES CXX_VISIBILITY_PRESET hidden VISIBILITY_INLINES_HIDDEN YES)
endif()

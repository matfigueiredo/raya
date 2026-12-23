# whisper.cpp reads this right after its project() (CMAKE_PROJECT_INCLUDE, in config.toml).
# With Visual Studio, Rust's cmake crate replaces CMake's own release flags and leaves the
# optimization out: speech took about 12 times longer to become text on Windows.
if(MSVC)
  foreach(lang C CXX)
    if(NOT CMAKE_${lang}_FLAGS_RELEASE MATCHES "/O2")
      string(APPEND CMAKE_${lang}_FLAGS_RELEASE " /O2 /Ob2 /DNDEBUG")
    endif()
  endforeach()
endif()

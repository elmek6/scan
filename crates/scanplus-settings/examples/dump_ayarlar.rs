//! Print stored setting names for the Python comparison script.

use std::io::{self, Write};

use scanplus_settings::{AdjustSetting, PrintSetting, Setting, SettingKey};

fn main() -> io::Result<()> {
    let mut output = io::stdout().lock();
    for key in Setting::ALL {
        writeln!(output, "Setting\t{}", key.stored_name())?;
    }
    for key in AdjustSetting::ALL {
        writeln!(output, "AdjustSetting\t{}", key.stored_name())?;
    }
    for key in PrintSetting::ALL {
        writeln!(output, "PrintSetting\t{}", key.stored_name())?;
    }
    Ok(())
}

use super::Chunk;

impl Chunk {
    pub fn constant(&mut self, value: f64) -> Result<u32, String> {
        let index = u32::try_from(self.constants.len()).map_err(|_| "too many constants")?;
        self.constants.push(value);
        Ok(index)
    }

    pub fn string_constant(&mut self, value: String) -> Result<u32, String> {
        let index = u32::try_from(self.strings.len()).map_err(|_| "too many strings")?;

        self.strings.push(value);

        Ok(index)
    }
}
